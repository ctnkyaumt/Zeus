//! The app icon picker's artwork: a set of tiles drawn from Zeus's own mark
//! (`assets/app-icons/*.svg`, the default being `packaging/icons/zeus.svg`),
//! each with a simpler version for small sizes (`assets/app-icons/small/`).
//! `scripts/app-icons.py` draws all of them; edit it, not the SVGs.
//!
//! On macOS and Linux the choice changes the running app's icon only: the
//! macOS Dock tile, the window icon, the tray item and the Windows taskbar
//! badge; the installed bundle's own icon (Finder, the launcher, the file on
//! disk) is never modified. On Windows it also updates Desktop and Start Menu
//! `.lnk` shortcuts pointing to `zeus.exe` so they match the chosen icon
//! (restoring `zeus.exe,0` for [`AppIcon::Default`]), while leaving `zeus.exe`
//! itself unmodified.

use std::sync::atomic::{AtomicU8, Ordering};

use serde::{Deserialize, Serialize};

/// One icon the picker offers. All are free; none is locked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppIcon {
    /// Zeus's own black tile.
    #[default]
    Default,
    Lagoon,
    Meadow,
    Orchid,
    Sunset,
    Ocean,
    Mint,
    Graphite,
    Midnight,
    Paper,
    Glow,
    LongShadow,
    Starfield,
    /// A flat #24D366 tile with Zeus's own mark: never another app's logo.
    Green,
}

impl AppIcon {
    /// Every icon, in the order the picker shows them.
    pub const ALL: [AppIcon; 14] = [
        AppIcon::Default,
        AppIcon::Lagoon,
        AppIcon::Meadow,
        AppIcon::Orchid,
        AppIcon::Sunset,
        AppIcon::Ocean,
        AppIcon::Mint,
        AppIcon::Graphite,
        AppIcon::Midnight,
        AppIcon::Paper,
        AppIcon::Glow,
        AppIcon::LongShadow,
        AppIcon::Starfield,
        AppIcon::Green,
    ];

    /// The name shown on hover and read out by screen readers.
    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "Zeus",
            Self::Lagoon => "Lagoon",
            Self::Meadow => "Meadow",
            Self::Orchid => "Orchid",
            Self::Sunset => "Sunset",
            Self::Ocean => "Ocean",
            Self::Mint => "Mint",
            Self::Graphite => "Graphite",
            Self::Midnight => "Midnight",
            Self::Paper => "Paper",
            Self::Glow => "Glow",
            Self::LongShadow => "Long shadow",
            Self::Starfield => "Starfield",
            Self::Green => "Green",
        }
    }

    /// Filename-safe identifier for this icon variant.
    pub fn slug(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Lagoon => "lagoon",
            Self::Meadow => "meadow",
            Self::Orchid => "orchid",
            Self::Sunset => "sunset",
            Self::Ocean => "ocean",
            Self::Mint => "mint",
            Self::Graphite => "graphite",
            Self::Midnight => "midnight",
            Self::Paper => "paper",
            Self::Glow => "glow",
            Self::LongShadow => "longshadow",
            Self::Starfield => "starfield",
            Self::Green => "green",
        }
    }

    /// The icon's artwork.
    pub fn svg(self) -> &'static [u8] {
        match self {
            Self::Default => include_bytes!("../packaging/icons/zeus.svg"),
            Self::Lagoon => include_bytes!("../assets/app-icons/lagoon.svg"),
            Self::Meadow => include_bytes!("../assets/app-icons/meadow.svg"),
            Self::Orchid => include_bytes!("../assets/app-icons/orchid.svg"),
            Self::Sunset => include_bytes!("../assets/app-icons/sunset.svg"),
            Self::Ocean => include_bytes!("../assets/app-icons/ocean.svg"),
            Self::Mint => include_bytes!("../assets/app-icons/mint.svg"),
            Self::Graphite => include_bytes!("../assets/app-icons/graphite.svg"),
            Self::Midnight => include_bytes!("../assets/app-icons/midnight.svg"),
            Self::Paper => include_bytes!("../assets/app-icons/paper.svg"),
            Self::Glow => include_bytes!("../assets/app-icons/glow.svg"),
            Self::LongShadow => include_bytes!("../assets/app-icons/longshadow.svg"),
            Self::Starfield => include_bytes!("../assets/app-icons/starfield.svg"),
            Self::Green => include_bytes!("../assets/app-icons/green.svg"),
        }
    }

    /// The artwork below 40 pixels (the tray, the taskbar): the same tile
    /// with a heavier mark and none of the shading or scenery, which only
    /// blur at that size.
    pub fn small_svg(self) -> &'static [u8] {
        match self {
            Self::Default => include_bytes!("../packaging/icons/zeus-small.svg"),
            Self::Lagoon => include_bytes!("../assets/app-icons/small/lagoon.svg"),
            Self::Meadow => include_bytes!("../assets/app-icons/small/meadow.svg"),
            Self::Orchid => include_bytes!("../assets/app-icons/small/orchid.svg"),
            Self::Sunset => include_bytes!("../assets/app-icons/small/sunset.svg"),
            Self::Ocean => include_bytes!("../assets/app-icons/small/ocean.svg"),
            Self::Mint => include_bytes!("../assets/app-icons/small/mint.svg"),
            Self::Graphite => include_bytes!("../assets/app-icons/small/graphite.svg"),
            Self::Midnight => include_bytes!("../assets/app-icons/small/midnight.svg"),
            Self::Paper => include_bytes!("../assets/app-icons/small/paper.svg"),
            Self::Glow => include_bytes!("../assets/app-icons/small/glow.svg"),
            Self::LongShadow => include_bytes!("../assets/app-icons/small/longshadow.svg"),
            Self::Starfield => include_bytes!("../assets/app-icons/small/starfield.svg"),
            Self::Green => include_bytes!("../assets/app-icons/small/green.svg"),
        }
    }

    /// The artwork to draw at `size` pixels square.
    pub fn svg_for(self, size: usize) -> &'static [u8] {
        if size < SMALL_BELOW {
            self.small_svg()
        } else {
            self.svg()
        }
    }

    fn index(self) -> u8 {
        Self::ALL.iter().position(|icon| *icon == self).unwrap_or(0) as u8
    }
}

/// Below this many pixels an icon draws its small artwork.
pub const SMALL_BELOW: usize = 40;

/// The icon the running app wears. The tray and taskbar draw through plain
/// functions (`util::app_icon_rgba`), so the choice lives here, not in them.
static CURRENT: AtomicU8 = AtomicU8::new(0);

/// The icon in use now.
pub fn current() -> AppIcon {
    AppIcon::ALL
        .get(CURRENT.load(Ordering::Relaxed) as usize)
        .copied()
        .unwrap_or_default()
}

/// Makes `icon` the one every icon surface draws from now on.
pub fn set_current(icon: AppIcon) {
    CURRENT.store(icon.index(), Ordering::Relaxed);
}

/// `icon` rasterized to straight-alpha RGBA at `size` pixels square.
pub fn rgba(icon: AppIcon, size: usize) -> Option<Vec<u8>> {
    crate::util::render_mark(icon.svg_for(size), size)
}

/// Multi-size PNG-in-ICO payload for `icon` (16, 24, 32, 48, 64, and 256 px).
pub fn encode_ico(icon: AppIcon) -> Option<Vec<u8>> {
    const SIZES: [usize; 6] = [16, 24, 32, 48, 64, 256];
    let mut entries = Vec::with_capacity(SIZES.len());
    for size in SIZES {
        let pixels = rgba(icon, size)?;
        let side = u32::try_from(size).ok()?;
        let image = image::RgbaImage::from_raw(side, side, pixels)?;
        let mut png = std::io::Cursor::new(Vec::new());
        image.write_to(&mut png, image::ImageFormat::Png).ok()?;
        entries.push((size, png.into_inner()));
    }

    let count = u16::try_from(entries.len()).ok()?;
    let header_len = 6usize + entries.len() * 16;
    let payload_len: usize = entries.iter().map(|(_, png)| png.len()).sum();
    let mut out = Vec::with_capacity(header_len + payload_len);

    // ICONDIR: reserved (0), type (1 = icon), image count.
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());

    let mut offset = header_len;
    for (size, png) in &entries {
        let dim = if *size == 256 {
            0
        } else {
            u8::try_from(*size).ok()?
        };
        let bytes_in_res = u32::try_from(png.len()).ok()?;
        let image_offset = u32::try_from(offset).ok()?;
        out.push(dim);
        out.push(dim);
        out.push(0); // color count
        out.push(0); // reserved
        out.extend_from_slice(&1u16.to_le_bytes()); // planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        out.extend_from_slice(&bytes_in_res.to_le_bytes());
        out.extend_from_slice(&image_offset.to_le_bytes());
        offset = offset.checked_add(png.len())?;
    }

    for (_, png) in &entries {
        out.extend_from_slice(png);
    }
    Some(out)
}

/// Updates Windows Desktop and Start Menu `.lnk` shortcuts pointing to
/// `zeus.exe` so they display `icon`, or `zeus.exe,0` for [`AppIcon::Default`].
pub fn sync_windows_shortcuts(state_dir: &std::path::Path, icon: AppIcon) {
    #[cfg(windows)]
    windows_shortcuts::sync(state_dir, icon);
    #[cfg(not(windows))]
    {
        let _ = (state_dir, icon);
    }
}

#[cfg(windows)]
mod windows_shortcuts {
    use std::borrow::Cow;
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::path::{Path, PathBuf};

    use windows::Win32::Foundation::{RPC_E_CHANGED_MODE, S_FALSE, S_OK};
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoTaskMemFree, CoUninitialize, IPersistFile, STGM_READWRITE,
    };
    use windows::Win32::UI::Shell::Common::ITEMIDLIST;
    use windows::Win32::UI::Shell::{
        FOLDERID_Desktop, FOLDERID_Programs, GPFIDL_DEFAULT, ILFree, IShellLinkW, KF_FLAG_DEFAULT,
        SHCNE_ASSOCCHANGED, SHCNE_UPDATEITEM, SHCNF_IDLIST, SHCNF_PATHW, SHChangeNotify,
        SHGetKnownFolderPath, SHGetPathFromIDListEx, ShellLink,
    };
    use windows::core::{GUID, HSTRING, Interface, PWSTR};

    use super::{AppIcon, encode_ico};

    const PATH_BUF_LEN: usize = 1024;

    pub(super) struct ComGuard {
        uninit: bool,
    }

    impl ComGuard {
        pub(super) fn init() -> Result<Self, String> {
            // SAFETY: `pvreserved` is `None` as required; initializing COM on this
            // thread in apartment-threaded mode for Windows Shell objects.
            let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            if hr == S_OK || hr == S_FALSE {
                Ok(Self { uninit: true })
            } else if hr == RPC_E_CHANGED_MODE {
                Ok(Self { uninit: false })
            } else {
                Err(format!("COM initialization failed: {hr}"))
            }
        }
    }

    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.uninit {
                // SAFETY: balanced with a `CoInitializeEx` call on this thread that
                // returned `S_OK` or `S_FALSE`.
                unsafe { CoUninitialize() };
            }
        }
    }

    struct CoTaskMemStr(PWSTR);

    impl Drop for CoTaskMemStr {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: `self.0` was allocated by COM (`CoTaskMemAlloc`) and not yet freed.
                unsafe { CoTaskMemFree(Some(self.0.0.cast())) };
            }
        }
    }

    struct PidlGuard(*mut ITEMIDLIST);

    impl Drop for PidlGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: `self.0` was returned by `IShellLinkW::GetIDList` and not yet freed.
                unsafe { ILFree(Some(self.0.cast_const())) };
            }
        }
    }

    pub(super) fn utf16_z_to_path(buf: &[u16]) -> Option<PathBuf> {
        let len = buf.iter().position(|&unit| unit == 0).unwrap_or(buf.len());
        if len == 0 {
            None
        } else {
            Some(PathBuf::from(OsString::from_wide(&buf[..len])))
        }
    }

    fn strip_verbatim(path: &Path) -> Cow<'_, Path> {
        let Some(text) = path.to_str() else {
            return Cow::Borrowed(path);
        };
        if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
            return Cow::Owned(PathBuf::from(format!(r"\\{rest}")));
        }
        match text.strip_prefix(r"\\?\") {
            Some(rest) if rest.as_bytes().get(1) == Some(&b':') => Cow::Owned(PathBuf::from(rest)),
            _ => Cow::Borrowed(path),
        }
    }

    pub(super) fn same_windows_path(a: &Path, b: &Path) -> bool {
        let norm = |path: &Path| {
            strip_verbatim(path)
                .to_string_lossy()
                .replace('/', "\\")
                .to_lowercase()
        };
        if norm(a) == norm(b) {
            return true;
        }
        if let (Ok(ca), Ok(cb)) = (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
            return norm(&ca) == norm(&cb);
        }
        false
    }

    fn matches_zeus_target(target: &Path, current_exe: &Path) -> bool {
        same_windows_path(target, current_exe)
    }

    fn known_folder(id: &GUID) -> Option<PathBuf> {
        // SAFETY: `id` points to a static `FOLDERID_*` GUID and `SHGetKnownFolderPath`
        // returns a `CoTaskMemAlloc`-allocated NUL-terminated UTF-16 string on success.
        let raw = unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) }.ok()?;
        let _guard = CoTaskMemStr(raw);
        if raw.is_null() {
            return None;
        }
        // SAFETY: `SHGetKnownFolderPath` succeeded and returned a non-null NUL-terminated string.
        let wide = unsafe { raw.as_wide() };
        if wide.is_empty() {
            None
        } else {
            Some(PathBuf::from(OsString::from_wide(wide)))
        }
    }

    fn shortcut_target(link: &IShellLinkW) -> Option<PathBuf> {
        // SAFETY: `link` is a valid `IShellLinkW` COM interface on this STA thread.
        if let Ok(pidl) = unsafe { link.GetIDList() } {
            let _guard = PidlGuard(pidl);
            if !pidl.is_null() {
                let mut buf = [0u16; PATH_BUF_LEN];
                // SAFETY: `pidl` is non-null and valid until `_guard` drops; `buf` is writable.
                if unsafe { SHGetPathFromIDListEx(pidl.cast_const(), &mut buf, GPFIDL_DEFAULT) }
                    .as_bool()
                    && let Some(path) = utf16_z_to_path(&buf)
                {
                    return Some(path);
                }
            }
        }

        // Fall back to `IShellLinkW::GetPath` (slot 3 after `IUnknown`) for shortcuts
        // without an IDList (e.g., `EXP_SZ_LINK`), avoiding `Win32_Storage_FileSystem`.
        type GetPathFn = unsafe extern "system" fn(
            *mut std::ffi::c_void,
            PWSTR,
            i32,
            *mut std::ffi::c_void,
            u32,
        ) -> windows::core::HRESULT;

        let mut buf = [0u16; PATH_BUF_LEN];
        // SAFETY: `link.as_raw()` is a valid COM interface pointer whose first word is the
        // `IShellLinkW` vtable: 3 `IUnknown` entries followed by `GetPath` at index 3.
        unsafe {
            let vtable = *link.as_raw().cast::<*const *const std::ffi::c_void>();
            let get_path =
                std::mem::transmute::<*const std::ffi::c_void, GetPathFn>(*vtable.add(3));
            let len = i32::try_from(buf.len()).unwrap_or(i32::MAX);
            let hr = get_path(
                link.as_raw(),
                PWSTR(buf.as_mut_ptr()),
                len,
                std::ptr::null_mut(),
                0,
            );
            if hr == S_OK {
                return utf16_z_to_path(&buf);
            }
        }
        None
    }

    fn update_shortcut(
        lnk: &Path,
        current_exe: &Path,
        icon_location: &Path,
        icon_index: i32,
    ) -> windows::core::Result<bool> {
        // SAFETY: COM is initialized on this thread by `ComGuard` in the caller;
        // `ShellLink` implements `IShellLinkW` and `IPersistFile`.
        let link: IShellLinkW =
            unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }?;
        let persist: IPersistFile = link.cast()?;
        let lnk_h = HSTRING::from(lnk.as_os_str());
        // SAFETY: `lnk_h` is a valid NUL-terminated path for `IPersistFile::Load`.
        unsafe { persist.Load(&lnk_h, STGM_READWRITE) }?;

        let Some(target) = shortcut_target(&link) else {
            return Ok(false);
        };
        if !matches_zeus_target(&target, current_exe) {
            return Ok(false);
        }

        let icon_clean = strip_verbatim(icon_location);
        let mut current_buf = [0u16; PATH_BUF_LEN];
        let mut current_index = 0i32;
        // SAFETY: `current_buf` and `current_index` are valid out-parameters.
        if unsafe { link.GetIconLocation(&mut current_buf, &mut current_index) }.is_ok()
            && current_index == icon_index
            && let Some(current_icon) = utf16_z_to_path(&current_buf)
            && same_windows_path(&current_icon, &icon_clean)
        {
            return Ok(false);
        }

        let icon_h = HSTRING::from(icon_clean.as_os_str());
        // SAFETY: `icon_h` is a valid NUL-terminated UTF-16 path.
        unsafe { link.SetIconLocation(&icon_h, icon_index) }?;
        // SAFETY: `lnk_h` matches the loaded `.lnk` file and saves updates in place.
        unsafe { persist.Save(&lnk_h, true) }?;

        let wide: Vec<u16> = lnk
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let item = wide.as_ptr().cast();
        // SAFETY: `wide` is a NUL-terminated UTF-16 path matching `SHCNF_PATHW`.
        unsafe { SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW, Some(item), None) };
        Ok(true)
    }

    pub(super) fn update_shortcuts_in_dirs(
        dirs: &[PathBuf],
        current_exe: &Path,
        icon_location: &Path,
        icon_index: i32,
    ) -> usize {
        let Ok(_com) = ComGuard::init() else {
            log::warn!("could not initialize COM for shortcut icon sync");
            return 0;
        };
        let mut updated = 0usize;
        for dir in dirs {
            let Ok(entries) = std::fs::read_dir(dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                let is_lnk = path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"));
                if !is_lnk || !path.is_file() {
                    continue;
                }
                match update_shortcut(&path, current_exe, icon_location, icon_index) {
                    Ok(true) => updated += 1,
                    Ok(false) => {}
                    Err(error) => {
                        log::debug!("skipping shortcut {}: {error}", path.display());
                    }
                }
            }
        }
        if updated > 0 {
            // SAFETY: notifies Windows Explorer that icon associations changed.
            unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
        }
        updated
    }

    pub(super) fn sync(state_dir: &Path, icon: AppIcon) {
        let Ok(current_exe) = std::env::current_exe() else {
            return;
        };
        let (icon_location, icon_index) = if icon == AppIcon::Default {
            (current_exe.clone(), 0)
        } else {
            let Some(ico_bytes) = encode_ico(icon) else {
                log::warn!("could not encode Windows icon for {}", icon.slug());
                return;
            };
            let icons_dir = state_dir.join("icons");
            if let Err(error) = std::fs::create_dir_all(&icons_dir) {
                log::warn!("could not create {}: {error}", icons_dir.display());
                return;
            }
            let ico_path = icons_dir.join(format!("zeus-{}.ico", icon.slug()));
            if std::fs::read(&ico_path).ok().as_deref() != Some(ico_bytes.as_slice()) {
                let tmp_name = format!("zeus-{}.ico.tmp-{}", icon.slug(), std::process::id());
                let tmp_path = icons_dir.join(tmp_name);
                if let Err(error) = std::fs::write(&tmp_path, &ico_bytes) {
                    log::warn!("could not write {}: {error}", tmp_path.display());
                    return;
                }
                if let Err(error) = std::fs::rename(&tmp_path, &ico_path) {
                    let _ = std::fs::remove_file(&tmp_path);
                    if let Err(write_error) = std::fs::write(&ico_path, &ico_bytes) {
                        log::warn!(
                            "could not replace {}: {error}; fallback write failed: {write_error}",
                            ico_path.display()
                        );
                        return;
                    }
                }
            }
            (ico_path, 0)
        };

        let Ok(_com) = ComGuard::init() else {
            log::warn!("could not initialize COM to look up shortcut folders");
            return;
        };
        let mut dirs = Vec::new();
        for folder in [&FOLDERID_Desktop, &FOLDERID_Programs] {
            if let Some(dir) = known_folder(folder) {
                dirs.push(dir);
            }
        }
        if dirs.is_empty() {
            return;
        }
        update_shortcuts_in_dirs(&dirs, &current_exe, &icon_location, icon_index);
    }
}

/// The window icon, for platforms that take one from the application.
#[cfg(not(target_os = "macos"))]
pub fn window_icon(icon: AppIcon) -> egui::IconData {
    const SIZE: usize = 128;
    egui::IconData {
        rgba: rgba(icon, SIZE).unwrap_or_else(|| crate::util::app_icon_rgba(SIZE)),
        width: SIZE as u32,
        height: SIZE as u32,
    }
}

/// `icon` as a PNG for the Dock: the tile at 80% of a 512 square, the
/// margin macOS leaves around its own icons. 512 pixels is the Dock's
/// largest magnified tile on a 2x display; a 1024 square would only make
/// AppKit keep a four times larger decoded bitmap for as long as the app
/// runs, and take longer to rasterize on the interface thread.
#[cfg(target_os = "macos")]
fn dock_png(icon: AppIcon) -> Option<Vec<u8>> {
    const CANVAS: usize = 512;
    const TILE: usize = 412;
    let tile = rgba(icon, TILE)?;
    let mut canvas = vec![0u8; CANVAS * CANVAS * 4];
    let offset = (CANVAS - TILE) / 2;
    for row in 0..TILE {
        let from = row * TILE * 4;
        let to = ((row + offset) * CANVAS + offset) * 4;
        canvas[to..to + TILE * 4].copy_from_slice(&tile[from..from + TILE * 4]);
    }
    let image = image::RgbaImage::from_raw(CANVAS as u32, CANVAS as u32, canvas)?;
    let mut png = std::io::Cursor::new(Vec::new());
    image.write_to(&mut png, image::ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

/// The Dock icon Cargo runs get, as `main` installs it.
#[cfg(target_os = "macos")]
const DOCK_ICON: &[u8] = include_bytes!("../packaging/macos/icon-dock.png");

/// Puts `icon` on the Dock tile, on the main thread. A packaged app goes
/// back to its bundle's own icon for the default; an unbundled one to the
/// embedded Dock image.
#[cfg(target_os = "macos")]
pub fn apply_dock(icon: AppIcon) {
    if icon == AppIcon::Default {
        match fastframe_dock::set_icon(DOCK_ICON) {
            Ok(true) => {}
            Ok(false) => {
                crate::macos::set_dock_icon(None);
            }
            Err(error) => log::warn!("could not set the Dock icon: {error}"),
        }
    } else if let Some(png) = dock_png(icon) {
        if !crate::macos::set_dock_icon(Some(&png)) {
            log::warn!("could not set the Dock icon");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_renders_something_at_64_pixels() {
        for icon in AppIcon::ALL {
            for side in [64, 24] {
                let rgba = rgba(icon, side)
                    .unwrap_or_else(|| panic!("{icon:?} does not render at {side}"));
                assert_eq!(rgba.len(), side * side * 4, "{icon:?}");
                let opaque = rgba.chunks(4).filter(|pixel| pixel[3] > 200).count();
                assert!(
                    opaque > side * side / 2,
                    "{icon:?} is mostly empty at {side}"
                );
                assert!(
                    rgba.chunks(4).any(|pixel| pixel[3] == 0),
                    "{icon:?} has no rounded corners at {side}"
                );
            }
        }
    }

    #[test]
    fn icons_have_distinct_artwork_and_names() {
        for (index, icon) in AppIcon::ALL.iter().enumerate() {
            for other in &AppIcon::ALL[index + 1..] {
                assert_ne!(icon.svg(), other.svg());
                assert_ne!(icon.small_svg(), other.small_svg());
                assert_ne!(icon.label(), other.label());
            }
        }
    }

    #[test]
    fn the_choice_round_trips_through_settings_and_the_current_icon() {
        for icon in AppIcon::ALL {
            let settings = crate::settings::Settings {
                app_icon: icon,
                ..Default::default()
            };
            let json = serde_json::to_string(&settings).unwrap();
            let back: crate::settings::Settings = serde_json::from_str(&json).unwrap();
            assert_eq!(back.app_icon, icon);
            // What `set_current` stores, read back as `current` reads it.
            // The global itself is left alone: tests that draw the app's
            // icon run in parallel and read it.
            assert_eq!(AppIcon::ALL[usize::from(icon.index())], icon);
        }
        // A file from before the picker has none.
        let old: crate::settings::Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(old.app_icon, AppIcon::Default);
    }

    #[test]
    fn encode_ico_produces_valid_multi_size_png_ico_for_every_variant() {
        const SIZES: [u32; 6] = [16, 24, 32, 48, 64, 256];
        let mut slugs = std::collections::HashSet::new();

        for icon in AppIcon::ALL {
            assert!(slugs.insert(icon.slug()), "duplicate slug for {icon:?}");
            assert!(!icon.slug().is_empty());

            let ico = encode_ico(icon).unwrap_or_else(|| panic!("{icon:?} failed to encode ICO"));
            assert!(ico.len() > 6 + SIZES.len() * 16);
            assert_eq!(&ico[0..4], &[0, 0, 1, 0]);
            assert_eq!(u16::from_le_bytes([ico[4], ico[5]]), SIZES.len() as u16);

            let mut expected_offset = 6 + SIZES.len() * 16;
            for (index, &expected_size) in SIZES.iter().enumerate() {
                let entry_off = 6 + index * 16;
                let entry = &ico[entry_off..entry_off + 16];
                let expected_dim = if expected_size == 256 {
                    0u8
                } else {
                    expected_size as u8
                };
                assert_eq!(entry[0], expected_dim);
                assert_eq!(entry[1], expected_dim);
                assert_eq!(entry[2], 0);
                assert_eq!(entry[3], 0);
                assert_eq!(u16::from_le_bytes([entry[4], entry[5]]), 1);
                assert_eq!(u16::from_le_bytes([entry[6], entry[7]]), 32);
                let bytes_in_res = u32::from_le_bytes(entry[8..12].try_into().unwrap()) as usize;
                let image_offset = u32::from_le_bytes(entry[12..16].try_into().unwrap()) as usize;
                assert!(bytes_in_res > 8);
                assert_eq!(image_offset, expected_offset);

                let payload = &ico[image_offset..image_offset + bytes_in_res];
                assert_eq!(&payload[..8], b"\x89PNG\r\n\x1a\n");
                let format = image::ImageFormat::Png;
                let decoded = image::load_from_memory_with_format(payload, format)
                    .unwrap_or_else(|err| panic!("{icon:?} {expected_size} PNG: {err}"));
                assert_eq!(decoded.width(), expected_size);
                assert_eq!(decoded.height(), expected_size);

                expected_offset += bytes_in_res;
            }
            assert_eq!(expected_offset, ico.len());
        }
    }

    #[cfg(windows)]
    fn create_shortcut(
        lnk: &std::path::Path,
        target: &std::path::Path,
        icon: Option<(&std::path::Path, i32)>,
    ) {
        use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile};
        use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
        use windows::core::{HSTRING, Interface};

        let _com = windows_shortcuts::ComGuard::init().unwrap();
        // SAFETY: COM is initialized; `ShellLink` implements `IShellLinkW` and `IPersistFile`.
        unsafe {
            let link: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            link.SetPath(&HSTRING::from(target.as_os_str())).unwrap();
            if let Some((icon_path, icon_index)) = icon {
                link.SetIconLocation(&HSTRING::from(icon_path.as_os_str()), icon_index)
                    .unwrap();
            }
            let persist: IPersistFile = link.cast().unwrap();
            persist.Save(&HSTRING::from(lnk.as_os_str()), true).unwrap();
        }
    }

    #[cfg(windows)]
    fn read_shortcut_icon(lnk: &std::path::Path) -> (std::path::PathBuf, i32) {
        use windows::Win32::System::Com::{
            CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ,
        };
        use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
        use windows::core::{HSTRING, Interface};

        let _com = windows_shortcuts::ComGuard::init().unwrap();
        // SAFETY: COM is initialized; `ShellLink` implements `IShellLinkW` and `IPersistFile`.
        unsafe {
            let link: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            let persist: IPersistFile = link.cast().unwrap();
            persist
                .Load(&HSTRING::from(lnk.as_os_str()), STGM_READ)
                .unwrap();
            let mut buf = [0u16; 1024];
            let mut index = 0i32;
            link.GetIconLocation(&mut buf, &mut index).unwrap();
            let path = windows_shortcuts::utf16_z_to_path(&buf).unwrap_or_default();
            (path, index)
        }
    }

    #[cfg(windows)]
    #[test]
    fn windows_shortcut_icon_updates_matching_lnk_and_resets_default() {
        let dir = tempfile::tempdir().unwrap();
        let zeus_exe = dir.path().join("zeus.exe");
        let other_exe = dir.path().join("other.exe");
        std::fs::write(&zeus_exe, b"").unwrap();
        std::fs::write(&other_exe, b"").unwrap();

        let custom_ico = dir.path().join("zeus-lagoon.ico");
        std::fs::write(&custom_ico, encode_ico(AppIcon::Lagoon).unwrap()).unwrap();

        let zeus_lnk = dir.path().join("Zeus.lnk");
        let other_lnk = dir.path().join("Other.lnk");
        create_shortcut(&zeus_lnk, &zeus_exe, None);
        create_shortcut(&other_lnk, &other_exe, Some((&other_exe, 2)));

        let dirs = [dir.path().to_path_buf()];
        let updated = windows_shortcuts::update_shortcuts_in_dirs(&dirs, &zeus_exe, &custom_ico, 0);
        assert_eq!(updated, 1);

        let (zeus_icon, zeus_index) = read_shortcut_icon(&zeus_lnk);
        assert!(
            windows_shortcuts::same_windows_path(&zeus_icon, &custom_ico),
            "expected {}, got {}",
            custom_ico.display(),
            zeus_icon.display()
        );
        assert_eq!(zeus_index, 0);

        let (other_icon, other_index) = read_shortcut_icon(&other_lnk);
        assert!(
            windows_shortcuts::same_windows_path(&other_icon, &other_exe),
            "expected {}, got {}",
            other_exe.display(),
            other_icon.display()
        );
        assert_eq!(other_index, 2);

        // Second sync with the same icon is a no-op.
        let repeat = windows_shortcuts::update_shortcuts_in_dirs(&dirs, &zeus_exe, &custom_ico, 0);
        assert_eq!(repeat, 0);

        // Resetting back to Default points Zeus.lnk at zeus.exe,0 without touching Other.lnk.
        let reset = windows_shortcuts::update_shortcuts_in_dirs(&dirs, &zeus_exe, &zeus_exe, 0);
        assert_eq!(reset, 1);
        let (reset_icon, reset_index) = read_shortcut_icon(&zeus_lnk);
        assert!(
            windows_shortcuts::same_windows_path(&reset_icon, &zeus_exe),
            "expected {}, got {}",
            zeus_exe.display(),
            reset_icon.display()
        );
        assert_eq!(reset_index, 0);
        let (other_icon_after, other_index_after) = read_shortcut_icon(&other_lnk);
        assert!(windows_shortcuts::same_windows_path(
            &other_icon_after,
            &other_exe
        ));
        assert_eq!(other_index_after, 2);
    }

    #[cfg(windows)]
    #[test]
    fn windows_shortcut_icon_ignores_sibling_zeus_install() {
        let dir = tempfile::tempdir().unwrap();
        let install_a = dir.path().join("install-a");
        let install_b = dir.path().join("install-b");
        std::fs::create_dir_all(&install_a).unwrap();
        std::fs::create_dir_all(&install_b).unwrap();

        let zeus_a = install_a.join("zeus.exe");
        let zeus_b = install_b.join("zeus.exe");
        std::fs::write(&zeus_a, b"").unwrap();
        std::fs::write(&zeus_b, b"").unwrap();

        let custom_ico = install_a.join("zeus-lagoon.ico");
        std::fs::write(&custom_ico, encode_ico(AppIcon::Lagoon).unwrap()).unwrap();

        let shortcut_a = dir.path().join("Zeus A.lnk");
        let shortcut_b = dir.path().join("Zeus B.lnk");
        create_shortcut(&shortcut_a, &zeus_a, None);
        create_shortcut(&shortcut_b, &zeus_b, Some((&zeus_b, 0)));

        let dirs = [dir.path().to_path_buf()];
        let updated = windows_shortcuts::update_shortcuts_in_dirs(&dirs, &zeus_a, &custom_ico, 0);
        assert_eq!(updated, 1);

        let (icon_a, index_a) = read_shortcut_icon(&shortcut_a);
        assert!(windows_shortcuts::same_windows_path(&icon_a, &custom_ico));
        assert_eq!(index_a, 0);

        let (icon_b, index_b) = read_shortcut_icon(&shortcut_b);
        assert!(windows_shortcuts::same_windows_path(&icon_b, &zeus_b));
        assert_eq!(index_b, 0);
    }
}
