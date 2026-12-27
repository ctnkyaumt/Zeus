//! Keeps the computer, and on a video call the screen, awake while a call runs.
//!
//! Each call phase asks for what it needs: a voice call keeps the computer from
//! sleeping so the audio continues when nobody touches the mouse or keyboard; a
//! video call also keeps the screen from dimming or turning off. Tests and demos
//! only record what was requested and never talk to the desktop.

/// What a live call asks the system to keep awake.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Awake {
    /// Keep the computer awake; the screen may still sleep.
    Computer,
    /// Keep both the computer and the screen awake.
    Screen,
}

/// Holds the current keep-awake request until replaced or dropped.
pub struct KeepAwake {
    /// Whether requests actually reach the system. Off in tests and demos.
    real: bool,
    current: Option<Awake>,
    request: Option<std::sync::mpsc::Sender<()>>,
}

impl Default for KeepAwake {
    /// Tracks requests without asking the system: what tests and demos get.
    fn default() -> Self {
        Self::new(false)
    }
}

impl KeepAwake {
    /// `real` is ignored in tests, which never ask the system to stay awake.
    pub fn new(real: bool) -> Self {
        Self {
            real: real && !cfg!(test),
            current: None,
            request: None,
        }
    }

    /// The request held now, if any.
    pub fn current(&self) -> Option<Awake> {
        self.current
    }

    /// Applies `awake`, or releases any held request when `None`. Asking for
    /// the state already held leaves it alone, so this can be called every frame.
    pub fn set(&mut self, awake: Option<Awake>) {
        if self.current == awake {
            return;
        }
        self.current = awake;
        // Start the new request before dropping the old one so switching
        // between Computer and Screen leaves no gap and never joins on the UI thread.
        let request = awake.filter(|_| self.real).and_then(start);
        self.request = request;
    }
}

fn start(awake: Awake) -> Option<std::sync::mpsc::Sender<()>> {
    spawn(move |stopped| hold(awake, stopped))
}

fn spawn(
    run: impl FnOnce(std::sync::mpsc::Receiver<()>) + Send + 'static,
) -> Option<std::sync::mpsc::Sender<()>> {
    let (stop, stopped) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("keep-awake".into())
        .spawn(move || run(stopped))
        .inspect_err(|err| log::warn!("[CALL] could not start keep-awake thread: {err}"))
        .ok()?;
    Some(stop)
}

#[cfg(any(target_os = "linux", windows, target_os = "macos", test))]
fn wait(stopped: &std::sync::mpsc::Receiver<()>) {
    // Returns once the owning `Sender` is dropped or replaced.
    let _ = stopped.recv();
}

#[cfg(target_os = "linux")]
fn hold(awake: Awake, stopped: std::sync::mpsc::Receiver<()>) {
    let reason = match awake {
        Awake::Computer => "Call in progress",
        Awake::Screen => "Video call in progress",
    };
    let screen = if awake == Awake::Screen {
        ScreenSaver::inhibit(reason)
    } else {
        None
    };
    let sleep = logind(awake, reason);
    if screen.is_none() && sleep.is_none() {
        return;
    }
    wait(&stopped);
    drop(sleep);
    drop(screen);
}

#[cfg(target_os = "linux")]
struct ScreenSaver {
    proxy: zbus::blocking::Proxy<'static>,
    cookie: u32,
}

#[cfg(target_os = "linux")]
impl ScreenSaver {
    fn inhibit(reason: &str) -> Option<Self> {
        let connection = zbus::blocking::Connection::session()
            .inspect_err(|err| log::debug!("no session bus to keep the screen awake: {err}"))
            .ok()?;
        let proxy = zbus::blocking::Proxy::new(
            &connection,
            "org.freedesktop.ScreenSaver",
            "/org/freedesktop/ScreenSaver",
            "org.freedesktop.ScreenSaver",
        )
        .inspect_err(|err| log::debug!("no screen saver interface: {err}"))
        .ok()?;
        let cookie: u32 = proxy
            .call("Inhibit", &(crate::brand::NAME, reason))
            .inspect_err(|err| log::debug!("screen saver refused to inhibit: {err}"))
            .ok()?;
        Some(Self { proxy, cookie })
    }
}

#[cfg(target_os = "linux")]
impl Drop for ScreenSaver {
    fn drop(&mut self) {
        let _ = self.proxy.call::<_, _, ()>("UnInhibit", &(self.cookie,));
    }
}

#[cfg(target_os = "linux")]
fn logind(awake: Awake, reason: &str) -> Option<zbus::zvariant::OwnedFd> {
    let what = match awake {
        Awake::Computer => "sleep",
        Awake::Screen => "idle:sleep",
    };
    let connection = zbus::blocking::Connection::system()
        .inspect_err(|err| log::debug!("no system bus to keep the computer awake: {err}"))
        .ok()?;
    let proxy = zbus::blocking::Proxy::new(
        &connection,
        "org.freedesktop.login1",
        "/org/freedesktop/login1",
        "org.freedesktop.login1.Manager",
    )
    .inspect_err(|err| log::debug!("no logind interface: {err}"))
    .ok()?;
    proxy
        .call("Inhibit", &(what, crate::brand::NAME, reason, "block"))
        .inspect_err(|err| log::debug!("logind refused to inhibit: {err}"))
        .ok()
}

#[cfg(windows)]
fn hold(awake: Awake, stopped: std::sync::mpsc::Receiver<()>) {
    use windows_sys::Win32::System::Power::{
        ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState,
    };

    let flags = match awake {
        Awake::Computer => ES_CONTINUOUS | ES_SYSTEM_REQUIRED,
        Awake::Screen => ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED,
    };
    // SAFETY: `SetThreadExecutionState` takes plain bitflags and affects only this thread.
    if unsafe { SetThreadExecutionState(flags) } == 0 {
        log::debug!("Windows refused to keep the computer awake");
        return;
    }
    wait(&stopped);
    // SAFETY: `ES_CONTINUOUS` alone clears the state this thread requested above.
    unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
}

#[cfg(target_os = "macos")]
fn hold(awake: Awake, stopped: std::sync::mpsc::Receiver<()>) {
    use objc2::rc::autoreleasepool;
    use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};

    let options = match awake {
        Awake::Computer => NSActivityOptions::IdleSystemSleepDisabled,
        Awake::Screen => {
            NSActivityOptions::IdleDisplaySleepDisabled
                | NSActivityOptions::IdleSystemSleepDisabled
        }
    };
    let reason = match awake {
        Awake::Computer => "Call in progress",
        Awake::Screen => "Video call in progress",
    };
    autoreleasepool(|_| {
        let process = NSProcessInfo::processInfo();
        let text = NSString::from_str(reason);
        let activity = process.beginActivityWithOptions_reason(options, &text);
        wait(&stopped);
        // SAFETY: `activity` came from `beginActivityWithOptions_reason` on this process.
        unsafe { process.endActivity(&activity) };
    });
}

#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
fn hold(_awake: Awake, _stopped: std::sync::mpsc::Receiver<()>) {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn tests_never_ask_the_desktop() {
        let mut awake = KeepAwake::new(true);
        assert!(!awake.real);
        awake.set(Some(Awake::Computer));
        assert_eq!(awake.current(), Some(Awake::Computer));
        assert!(awake.request.is_none());
        awake.set(Some(Awake::Screen));
        assert_eq!(awake.current(), Some(Awake::Screen));
        assert!(awake.request.is_none());
        awake.set(None);
        assert_eq!(awake.current(), None);
        assert!(awake.request.is_none());
    }

    #[test]
    fn dropping_the_request_ends_its_thread() {
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        let request = spawn(move |stopped| {
            let _ = started_tx.send(());
            wait(&stopped);
            let _ = done_tx.send(());
        })
        .expect("keep-awake thread starts");
        started_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(done_rx.try_recv().is_err());
        drop(request);
        done_rx.recv_timeout(Duration::from_secs(2)).unwrap();
    }
}
