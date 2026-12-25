//! Daily append-only, privacy-safe file logging.
//!
//! Logs go to stderr and, in desktop sessions, to a daily `<brand>-YYYY-MM-DD.txt`
//! file inside `logs/`. Each launch appends a separator banner, midnight rollover
//! switches to the new day's file, files older than [`DEFAULT_KEEP_DAYS`] are
//! pruned, and messages are scrubbed before reaching disk or stderr.

use std::borrow::Cow;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// Number of daily log files retained by default.
pub const DEFAULT_KEEP_DAYS: usize = 30;

const LAUNCH_PREFIX: &str = "------------";
const LAUNCH_SUFFIX: &str = " launch------------";
const ROLLOVER_BANNER: &str = "------------continued from previous day------------";

const JID_DOMAINS: &[&str] = &[
    "@s.whatsapp.net",
    "@lid",
    "@g.us",
    "@broadcast",
    "@newsletter",
    "@hosted",
    "@bot",
    "@c.us",
];

const SECRET_PATTERNS: &[&str] = &[
    "oh=",
    "oe=",
    "token=",
    "access_token=",
    "apikey=",
    "api_key=",
    "secret=",
    "password=",
    "authorization:",
    "cookie",
    "set-cookie",
    "x-api-key",
    "session=",
    "auth=",
    "pass=",
    "pwd=",
    "sig=",
    "signature=",
    "media_key=",
    "enc_key=",
];

/// Rewrites a log line before it is written.
///
/// Receives the record (for its target, module path, and level) and the
/// formatted message, returning a replacement summary or `None` to keep the
/// normal line (which passes through [`sanitize_message`]).
pub type Redactor = fn(record: &log::Record<'_>, message: &str) -> Option<Cow<'static, str>>;

/// Returns today's local calendar date.
pub fn today_local() -> jiff::civil::Date {
    jiff::Zoned::now().date()
}

/// Returns the daily log file path for `date` inside `dir` (`<brand>-YYYY-MM-DD.txt`).
pub fn daily_log_path(dir: &Path, date: jiff::civil::Date) -> PathBuf {
    dir.join(format!("{}-{date}.txt", crate::brand::ID))
}

/// Formats `n` with its English ordinal suffix (`1st`, `2nd`, `3rd`, `4th`, ...).
pub fn ordinal(n: usize) -> String {
    let suffix = if (11..=13).contains(&(n % 100)) {
        "th"
    } else {
        match n % 10 {
            1 => "st",
            2 => "nd",
            3 => "rd",
            _ => "th",
        }
    };
    format!("{n}{suffix}")
}

/// Builds the launch separator banner for the `n`-th launch of the day.
pub fn launch_banner(n: usize) -> String {
    format!("{LAUNCH_PREFIX}{}{LAUNCH_SUFFIX}", ordinal(n))
}

fn is_launch_banner(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.starts_with(LAUNCH_PREFIX) && trimmed.ends_with(LAUNCH_SUFFIX)
}

/// Counts existing launch separator banners in a daily log file's contents.
pub fn count_launches(contents: &str) -> usize {
    contents
        .lines()
        .filter(|line| is_launch_banner(line))
        .count()
}

fn parse_daily_log_date(name: &str) -> Option<jiff::civil::Date> {
    let prefix = format!("{}-", crate::brand::ID);
    let rest = name.strip_prefix(&prefix)?.strip_suffix(".txt")?;
    if !is_iso_date(rest) {
        return None;
    }
    rest.parse::<jiff::civil::Date>().ok()
}

/// Removes the oldest daily `<brand>-YYYY-MM-DD.txt` files in `dir`, keeping
/// the newest `keep` files and leaving other files and directories untouched.
pub fn prune_old_logs(dir: &Path, keep: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut dated: Vec<(jiff::civil::Date, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_file() {
            continue;
        }
        let file_name = entry.file_name();
        let Some(name) = file_name.to_str() else {
            continue;
        };
        if let Some(date) = parse_daily_log_date(name) {
            dated.push((date, entry.path()));
        }
    }
    dated.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let excess = dated.len().saturating_sub(keep);
    for (_, path) in dated.into_iter().take(excess) {
        let _ = std::fs::remove_file(path);
    }
}

fn is_iso_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && bytes[5..7].iter().all(u8::is_ascii_digit)
        && bytes[8..10].iter().all(u8::is_ascii_digit)
}

fn is_surrounding_punct(c: char) -> bool {
    "()[]<>.,;:'\"".contains(c)
}

fn is_phone_byte(byte: u8) -> bool {
    byte.is_ascii_digit() || matches!(byte, b'+' | b'-' | b'(' | b')' | b'.')
}

fn is_valid_phone_shape(text: &str) -> bool {
    if text.is_empty() || is_iso_date(text) || text.parse::<std::net::Ipv4Addr>().is_ok() {
        return false;
    }
    if text.contains("..") || !text.bytes().all(is_phone_byte) {
        return false;
    }
    !text.bytes().skip(1).any(|byte| byte == b'+')
}

fn looks_like_phone_value(text: &str, min_digits_without_plus: usize) -> bool {
    if !is_valid_phone_shape(text) {
        return false;
    }
    if text.contains('.') && !text.starts_with('+') && text.matches('.').count() < 2 {
        return false;
    }
    let digits = text.bytes().filter(u8::is_ascii_digit).count();
    if text.starts_with('+') {
        digits >= 7
    } else {
        digits >= min_digits_without_plus
    }
}

fn strip_phone_prefix(text: &str) -> Option<(&str, usize)> {
    let lower = text.to_ascii_lowercase();
    for (prefix, min_digits) in [
        ("phone=", 7),
        ("phone:", 7),
        ("tel:", 7),
        ("tel=", 7),
        ("number=", 10),
        ("number:", 10),
    ] {
        if lower.starts_with(prefix) {
            return text.get(prefix.len()..).map(|rest| (rest, min_digits));
        }
    }
    None
}

fn looks_like_phone(word: &str) -> bool {
    let trimmed = word.trim_matches(is_surrounding_punct);
    if let Some((value, min_digits)) = strip_phone_prefix(trimmed) {
        let value = value.trim_matches(is_surrounding_punct);
        return looks_like_phone_value(value, min_digits);
    }
    looks_like_phone_value(trimmed, 10)
}

fn is_parenthesized_area_code(word: &str) -> Option<usize> {
    let outer = word.trim_matches(|c: char| is_surrounding_punct(c) && c != '(' && c != ')');
    let inner = outer.strip_prefix('(')?.strip_suffix(')')?;
    let len = inner.len();
    ((2..=5).contains(&len) && inner.bytes().all(|byte| byte.is_ascii_digit())).then_some(len)
}

fn is_phone_continuation(word: &str) -> Option<usize> {
    let lower = word.to_ascii_lowercase();
    if word.contains("://")
        || JID_DOMAINS.iter().any(|domain| lower.contains(domain))
        || SECRET_PATTERNS
            .iter()
            .any(|pattern| lower.contains(pattern))
    {
        return None;
    }
    let trimmed = word.trim_matches(is_surrounding_punct);
    if trimmed.starts_with('+') || !is_valid_phone_shape(trimmed) {
        return None;
    }
    if trimmed.contains('.') && trimmed.matches('.').count() < 2 {
        return None;
    }
    let digits = trimmed.bytes().filter(u8::is_ascii_digit).count();
    (1..=12).contains(&digits).then_some(digits)
}

fn phone_span_start(first_word: &str) -> Option<(usize, usize)> {
    let first_trimmed = first_word.trim_matches(is_surrounding_punct);
    if let Some(digits) = is_parenthesized_area_code(first_word) {
        return Some((digits, 10));
    }
    if let Some((value, min_digits)) = strip_phone_prefix(first_trimmed) {
        let value = value.trim_matches(is_surrounding_punct);
        if !is_valid_phone_shape(value) {
            return None;
        }
        let digits = value.bytes().filter(u8::is_ascii_digit).count();
        if digits == 0 {
            return None;
        }
        let min_total = if value.starts_with('+') {
            7
        } else {
            min_digits
        };
        return Some((digits, min_total));
    }
    if first_trimmed.starts_with('+') && is_valid_phone_shape(first_trimmed) {
        let digits = first_trimmed.bytes().filter(u8::is_ascii_digit).count();
        return (digits > 0).then_some((digits, 7));
    }
    None
}

fn phone_token_span(words: &[&str], start: usize) -> Option<usize> {
    if start + 1 >= words.len() {
        return None;
    }
    let (mut total_digits, min_total) = phone_span_start(words[start])?;

    let mut count = 1;
    for &next in words.iter().skip(start + 1).take(5) {
        let Some(digits) = is_phone_continuation(next) else {
            break;
        };
        if total_digits + digits > 15 {
            break;
        }
        total_digits += digits;
        count += 1;
    }

    (count >= 2 && total_digits >= min_total).then_some(count)
}

fn expects_secret_value(lower: &str) -> bool {
    (lower.contains("authorization:")
        && (lower.ends_with(':') || lower.ends_with("bearer") || lower.ends_with("basic")))
        || matches!(lower, "cookie:" | "set-cookie:" | "x-api-key:")
}

/// Scrubs URLs, WhatsApp JIDs, secret tokens, and phone-number-like tokens from
/// `message`, collapsing whitespace so every log entry stays a single line.
pub fn sanitize_message(message: &str) -> String {
    let words: Vec<&str> = message.split_whitespace().collect();
    let mut out = Vec::with_capacity(words.len());
    let mut redact_next = false;
    let mut idx = 0;

    while idx < words.len() {
        let word = words[idx];
        let lower = word.to_ascii_lowercase();
        if redact_next {
            out.push("<redacted>");
            redact_next = matches!(lower.as_str(), "bearer" | "basic");
            idx += 1;
            continue;
        }
        if word.contains("://") {
            out.push("<link>");
        } else if JID_DOMAINS.iter().any(|domain| lower.contains(domain)) {
            out.push("<jid>");
        } else if SECRET_PATTERNS
            .iter()
            .any(|pattern| lower.contains(pattern))
        {
            out.push("<redacted>");
            if expects_secret_value(&lower) {
                redact_next = true;
            }
        } else if lower == "bearer" && idx + 1 < words.len() {
            out.push("<redacted>");
            redact_next = true;
        } else if looks_like_phone(word) {
            out.push("<number>");
        } else if let Some(consumed) = phone_token_span(&words, idx) {
            out.push("<number>");
            idx += consumed;
            continue;
        } else {
            out.push(word);
        }
        idx += 1;
    }

    out.join(" ")
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FilterRule {
    target: String,
    level: log::LevelFilter,
}

/// Target-and-level filter compatible with `RUST_LOG` syntax.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogFilter {
    default: log::LevelFilter,
    rules: Vec<FilterRule>,
}

impl LogFilter {
    /// Parses a comma-separated `RUST_LOG`-style filter specification.
    ///
    /// Supports bare level directives (`warn`, `info`, ...), `target=level`
    /// directives, and bare `target` directives (`target=trace`). Defaults to
    /// [`log::LevelFilter::Error`] when no default level is specified.
    pub fn parse(spec: &str) -> Self {
        let mut default = log::LevelFilter::Error;
        let mut rules: Vec<FilterRule> = Vec::new();

        for part in spec.split(',') {
            let directive = part.trim();
            if directive.is_empty() {
                continue;
            }
            if let Some((target, level_str)) = directive.split_once('=') {
                let target = target.trim();
                if target.is_empty() {
                    continue;
                }
                if let Some(level) = parse_level(level_str) {
                    set_rule(&mut rules, target, level);
                }
            } else if let Some(level) = parse_level(directive) {
                default = level;
            } else {
                set_rule(&mut rules, directive, log::LevelFilter::Trace);
            }
        }

        Self { default, rules }
    }

    /// Returns the effective level filter for `target`.
    pub fn level_for(&self, target: &str) -> log::LevelFilter {
        self.rules
            .iter()
            .filter(|rule| target_matches(&rule.target, target))
            .max_by_key(|rule| rule.target.len())
            .map_or(self.default, |rule| rule.level)
    }

    /// Returns whether a record at `level` with `target` passes this filter.
    pub fn matches(&self, level: log::Level, target: &str) -> bool {
        level.to_level_filter() <= self.level_for(target)
    }

    /// Returns the highest log level enabled by any directive or the default.
    pub fn max_level(&self) -> log::LevelFilter {
        self.rules
            .iter()
            .map(|rule| rule.level)
            .fold(self.default, std::cmp::max)
    }
}

fn set_rule(rules: &mut Vec<FilterRule>, target: &str, level: log::LevelFilter) {
    if let Some(existing) = rules.iter_mut().find(|rule| rule.target == target) {
        existing.level = level;
    } else {
        rules.push(FilterRule {
            target: target.to_owned(),
            level,
        });
    }
}

fn target_matches(prefix: &str, target: &str) -> bool {
    if target == prefix {
        return true;
    }
    let Some(rest) = target.strip_prefix(prefix) else {
        return false;
    };
    rest.starts_with("::") || rest.starts_with('/')
}

fn parse_level(text: &str) -> Option<log::LevelFilter> {
    match text.trim().to_ascii_lowercase().as_str() {
        "off" => Some(log::LevelFilter::Off),
        "error" => Some(log::LevelFilter::Error),
        "warn" => Some(log::LevelFilter::Warn),
        "info" => Some(log::LevelFilter::Info),
        "debug" => Some(log::LevelFilter::Debug),
        "trace" => Some(log::LevelFilter::Trace),
        _ => None,
    }
}

struct DailyFileState {
    dir: PathBuf,
    date: jiff::civil::Date,
    file: File,
    keep_days: usize,
}

/// Thread-safe writer that tees log lines to stderr and a daily log file.
pub struct DailyFileWriter {
    state: Mutex<Option<DailyFileState>>,
}

impl DailyFileWriter {
    /// Opens `dir` for `date`, writes the launch banner, and prunes older daily logs.
    pub fn open(dir: &Path, date: jiff::civil::Date, keep_days: usize) -> std::io::Result<Self> {
        let file = open_launch_file(dir, date, keep_days)?;
        Ok(Self {
            state: Mutex::new(Some(DailyFileState {
                dir: dir.to_path_buf(),
                date,
                file,
                keep_days,
            })),
        })
    }

    /// Creates a stderr-only writer that never touches disk.
    pub fn stderr_only() -> Self {
        Self {
            state: Mutex::new(None),
        }
    }

    /// Writes `line` to stderr and, if file logging is active, to the daily
    /// file for `date` (rolling over when `date` changes).
    pub fn write_line_for_date(&self, date: jiff::civil::Date, line: &str) {
        let mut stderr = std::io::stderr().lock();
        let _ = stderr.write_all(line.as_bytes());
        let _ = stderr.flush();
        drop(stderr);
        self.write_file_only(date, line);
    }

    /// Writes `line` only to the active daily file for `date` and flushes it.
    pub fn write_file_only(&self, date: jiff::civil::Date, line: &str) {
        let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(state) = guard.as_mut() else {
            return;
        };
        if state.date != date {
            match open_rollover_file(&state.dir, date, state.keep_days) {
                Ok(new_file) => {
                    state.date = date;
                    state.file = new_file;
                }
                Err(_) => return,
            }
        }
        let _ = state.file.write_all(line.as_bytes());
        let _ = state.file.flush();
    }
}

fn ensure_private_dir(dir: &Path) -> std::io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(dir)?;
    restrict_directory(dir)
}

#[cfg(unix)]
fn restrict_directory(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;

    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))
}

#[cfg(not(unix))]
fn restrict_directory(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

fn separator_for_existing(file: &mut File) -> std::io::Result<&'static [u8]> {
    if file.metadata()?.len() == 0 {
        return Ok(b"");
    }
    file.seek(SeekFrom::End(-1))?;
    let mut last = [0_u8; 1];
    file.read_exact(&mut last)?;
    Ok(if last[0] == b'\n' { b"\n" } else { b"\n\n" })
}

fn count_launches_streaming(file: File) -> std::io::Result<usize> {
    let mut reader = BufReader::new(file);
    let mut buf = Vec::new();
    let mut count = 0;
    loop {
        buf.clear();
        if reader.read_until(b'\n', &mut buf)? == 0 {
            break;
        }
        let line = String::from_utf8_lossy(&buf);
        if is_launch_banner(&line) {
            count += 1;
        }
    }
    Ok(count)
}

fn inspect_launch_file(path: &Path) -> std::io::Result<(usize, &'static [u8])> {
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok((0, b"")),
        Err(error) => return Err(error),
    };
    let separator = separator_for_existing(&mut file)?;
    if separator.is_empty() {
        return Ok((0, separator));
    }
    file.seek(SeekFrom::Start(0))?;
    let launches = count_launches_streaming(file)?;
    Ok((launches, separator))
}

fn inspect_rollover_file(path: &Path) -> std::io::Result<&'static [u8]> {
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(b""),
        Err(error) => return Err(error),
    };
    separator_for_existing(&mut file)
}

fn open_launch_file(
    dir: &Path,
    date: jiff::civil::Date,
    keep_days: usize,
) -> std::io::Result<File> {
    ensure_private_dir(dir)?;
    let path = daily_log_path(dir, date);
    let (launches, separator) = inspect_launch_file(&path)?;
    let launch_no = launches + 1;
    let mut file = OpenOptions::new().create(true).append(true).open(&path)?;
    file.write_all(separator)?;
    writeln!(file, "{}", launch_banner(launch_no))?;
    file.flush()?;
    prune_old_logs(dir, keep_days);
    Ok(file)
}

fn open_rollover_file(
    dir: &Path,
    date: jiff::civil::Date,
    keep_days: usize,
) -> std::io::Result<File> {
    ensure_private_dir(dir)?;
    let path = daily_log_path(dir, date);
    let separator = inspect_rollover_file(&path)?;
    let mut file = OpenOptions::new().create(true).append(true).open(&path)?;
    file.write_all(separator)?;
    writeln!(file, "{ROLLOVER_BANNER}")?;
    file.flush()?;
    prune_old_logs(dir, keep_days);
    Ok(file)
}

/// Formats a single payload-omitted panic line for the daily log file.
pub fn format_panic_line(
    now: &jiff::Zoned,
    app: &str,
    thread_name: Option<&str>,
    location: Option<&std::panic::Location<'_>>,
) -> String {
    let stamp = now.strftime("%Y-%m-%d %H:%M:%S%:z");
    let thread = thread_name.unwrap_or("unnamed");
    let place = location.map_or_else(|| "unknown location".to_owned(), ToString::to_string);
    let head = format!("[{stamp} ERROR {app}::panic]");
    format!("{head} panic on thread {thread:?} at {place} (payload omitted)\n")
}

fn format_record_line(
    now: &jiff::Zoned,
    record: &log::Record<'_>,
    redact: Option<Redactor>,
) -> String {
    let raw = record.args().to_string();
    let message: Cow<'_, str> = match redact.and_then(|f| f(record, &raw)) {
        Some(summary) => summary,
        None => Cow::Owned(sanitize_message(&raw)),
    };
    let stamp = now.strftime("%Y-%m-%d %H:%M:%S%:z");
    let level = record.level();
    let target = record.target();
    format!("[{stamp} {level} {target}] {message}\n")
}

struct ZeusLogger {
    filter: LogFilter,
    writer: Arc<DailyFileWriter>,
    redact: Option<Redactor>,
}

impl log::Log for ZeusLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        self.filter.matches(metadata.level(), metadata.target())
    }

    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let now = jiff::Zoned::now();
        let line = format_record_line(&now, record, self.redact);
        self.writer.write_line_for_date(now.date(), &line);
    }

    fn flush(&self) {
        let _ = std::io::stderr().lock().flush();
    }
}

/// Builder configuring Zeus's daily logger and panic hooks.
#[derive(Clone, Debug)]
#[must_use = "nothing is logged until `init` is called"]
pub struct Logging {
    app: &'static str,
    version: &'static str,
    filter: String,
    logs_dir: Option<PathBuf>,
    panic_log: Option<PathBuf>,
    redact: Option<Redactor>,
    keep_days: usize,
}

impl Logging {
    /// Creates logging settings for `app` at `version`.
    pub fn new(app: &'static str, version: &'static str) -> Self {
        Self {
            app,
            version,
            filter: "warn".to_owned(),
            logs_dir: None,
            panic_log: None,
            redact: None,
            keep_days: DEFAULT_KEEP_DAYS,
        }
    }

    /// Sets the fallback filter used when `RUST_LOG` is unset.
    pub fn filter(mut self, default: impl Into<String>) -> Self {
        self.filter = default.into();
        self
    }

    /// Enables daily file logging (`<app>-YYYY-MM-DD.txt`) inside `dir`.
    pub fn logs_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.logs_dir = Some(dir.into());
        self
    }

    /// Appends payload-omitted panic records to `path`.
    pub fn panic_log(mut self, path: impl Into<PathBuf>) -> Self {
        self.panic_log = Some(path.into());
        self
    }

    /// Sets a target-level redactor that runs before [`sanitize_message`].
    pub fn redact(mut self, redactor: Redactor) -> Self {
        self.redact = Some(redactor);
        self
    }

    /// Sets how many daily log files to retain (default [`DEFAULT_KEEP_DAYS`]).
    pub fn keep_days(mut self, keep_days: usize) -> Self {
        self.keep_days = keep_days;
        self
    }

    /// Installs the global logger and panic hooks, then logs the startup banner.
    ///
    /// # Errors
    ///
    /// Returns [`log::SetLoggerError`] if another global logger is already installed.
    pub fn init(self) -> Result<(), log::SetLoggerError> {
        let rust_log = std::env::var("RUST_LOG").ok();
        let filter = LogFilter::parse(rust_log.as_deref().unwrap_or(&self.filter));
        let max_level = filter.max_level();

        let (writer, file_error) = match &self.logs_dir {
            Some(dir) => match DailyFileWriter::open(dir, today_local(), self.keep_days) {
                Ok(writer) => (Arc::new(writer), None),
                Err(error) => (
                    Arc::new(DailyFileWriter::stderr_only()),
                    Some((dir.clone(), error)),
                ),
            },
            None => (Arc::new(DailyFileWriter::stderr_only()), None),
        };

        if let Some(panic_log) = &self.panic_log {
            fastframe_log::log_panics_with(
                panic_log,
                self.app,
                self.version,
                fastframe_log::PanicMessage::Omit,
            );
        }
        if self.logs_dir.is_some() {
            let panic_writer = Arc::clone(&writer);
            let app = self.app;
            let previous = self.panic_log.is_some().then(std::panic::take_hook);
            std::panic::set_hook(Box::new(move |info| {
                if let Some(prev) = &previous {
                    prev(info);
                }
                let now = jiff::Zoned::now();
                let thread = std::thread::current();
                let line = format_panic_line(&now, app, thread.name(), info.location());
                if previous.is_none() {
                    let _ = std::io::stderr().lock().write_all(line.as_bytes());
                }
                panic_writer.write_file_only(now.date(), &line);
            }));
        }

        let logger = ZeusLogger {
            filter,
            writer,
            redact: self.redact,
        };
        log::set_boxed_logger(Box::new(logger))?;
        log::set_max_level(max_level);

        if let Some((dir, error)) = file_error {
            let path = dir.display();
            log::warn!(target: self.app, "not keeping a log file in {path}: {error}");
        }
        log::info!(target: self.app, "{}", self.start_line());
        Ok(())
    }

    fn start_line(&self) -> String {
        let (os, arch) = (std::env::consts::OS, std::env::consts::ARCH);
        format!("Starting {} {} on {os} ({arch})", self.app, self.version)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinal_and_launch_banner_handle_english_suffixes() {
        let cases = [
            (0, "0th"),
            (1, "1st"),
            (2, "2nd"),
            (3, "3rd"),
            (4, "4th"),
            (11, "11th"),
            (12, "12th"),
            (13, "13th"),
            (21, "21st"),
            (22, "22nd"),
            (23, "23rd"),
            (111, "111th"),
            (112, "112th"),
            (113, "113th"),
        ];
        for (n, expected) in cases {
            assert_eq!(ordinal(n), expected, "{n}");
        }
        assert_eq!(launch_banner(1), "------------1st launch------------");
        assert_eq!(launch_banner(2), "------------2nd launch------------");
        assert_eq!(launch_banner(3), "------------3rd launch------------");
        assert_eq!(launch_banner(11), "------------11th launch------------");

        let b1 = launch_banner(1);
        let b2 = launch_banner(2);
        let ts = "[2026-12-03 10:00:00+03:00 INFO zeus] ok";
        let sample = format!("{b1}\n{ts}\n{ROLLOVER_BANNER}\n  {b2}  \n");
        assert_eq!(count_launches(&sample), 2);
        assert_eq!(count_launches(""), 0);
    }

    #[test]
    fn same_day_relaunches_append_with_incrementing_launch_banners() {
        let dir = tempfile::tempdir().unwrap();
        let day = jiff::civil::Date::new(2026, 12, 3).unwrap();
        let line1 = "[2026-12-03 09:00:00+03:00 INFO zeus] first line\n";
        let line2 = "[2026-12-03 10:00:00+03:00 WARN zeus] partial";
        let line3 = "[2026-12-03 11:00:00+03:00 INFO zeus] third line\n";

        {
            let w1 = DailyFileWriter::open(dir.path(), day, DEFAULT_KEEP_DAYS).unwrap();
            w1.write_file_only(day, line1);
        }
        {
            let w2 = DailyFileWriter::open(dir.path(), day, DEFAULT_KEEP_DAYS).unwrap();
            // Simulate a crash leaving an unterminated partial line before the 3rd launch.
            w2.write_file_only(day, line2);
        }
        {
            let w3 = DailyFileWriter::open(dir.path(), day, DEFAULT_KEEP_DAYS).unwrap();
            w3.write_file_only(day, line3);
        }

        let mut entries = std::fs::read_dir(dir.path()).unwrap();
        let only = entries.next().unwrap().unwrap().file_name();
        assert_eq!(only.to_string_lossy(), "zeus-2026-12-03.txt");
        assert!(entries.next().is_none());

        let path = daily_log_path(dir.path(), day);
        let text = std::fs::read_to_string(path).unwrap();
        assert_eq!(count_launches(&text), 3);
        let first = text.find("------------1st launch------------").unwrap();
        let second = text.find("------------2nd launch------------").unwrap();
        let third = text.find("------------3rd launch------------").unwrap();
        assert!(first < second && second < third);
        assert!(text.contains("first line"));
        let crash_sep = "partial\n\n------------3rd launch------------";
        assert!(text.contains(crash_sep));
        assert!(text.contains("third line"));
    }

    #[test]
    fn different_days_write_separate_daily_files() {
        let dir = tempfile::tempdir().unwrap();
        let day1 = jiff::civil::Date::new(2026, 12, 3).unwrap();
        let day2 = jiff::civil::Date::new(2026, 12, 4).unwrap();
        let before = "[2026-12-03 23:59:59+03:00 INFO zeus] before\n";
        let after = "[2026-12-04 00:00:01+03:00 INFO zeus] after\n";
        let morning = "[2026-12-04 08:00:00+03:00 INFO zeus] morning\n";

        let writer = DailyFileWriter::open(dir.path(), day1, DEFAULT_KEEP_DAYS).unwrap();
        writer.write_file_only(day1, before);
        writer.write_file_only(day2, after);
        drop(writer);

        let path1 = daily_log_path(dir.path(), day1);
        let path2 = daily_log_path(dir.path(), day2);
        assert!(path1.is_file());
        assert!(path2.is_file());

        let text1 = std::fs::read_to_string(&path1).unwrap();
        let text2 = std::fs::read_to_string(&path2).unwrap();
        assert!(text1.contains("------------1st launch------------"));
        assert!(text1.contains("before"));
        assert!(!text1.contains("after"));
        assert!(text2.contains(ROLLOVER_BANNER));
        assert!(text2.contains("after"));
        assert!(!text2.contains("before"));

        // A rollover banner does not consume the 1st launch counter for day2.
        let relaunch = DailyFileWriter::open(dir.path(), day2, DEFAULT_KEEP_DAYS).unwrap();
        relaunch.write_file_only(day2, morning);
        drop(relaunch);
        let text2 = std::fs::read_to_string(path2).unwrap();
        assert_eq!(count_launches(&text2), 1);
        assert!(text2.contains("------------1st launch------------"));
    }

    #[test]
    fn prune_old_logs_keeps_newest_daily_files_and_ignores_other_files() {
        let dir = tempfile::tempdir().unwrap();
        let dates = [
            jiff::civil::Date::new(2026, 11, 29).unwrap(),
            jiff::civil::Date::new(2026, 11, 30).unwrap(),
            jiff::civil::Date::new(2026, 12, 1).unwrap(),
            jiff::civil::Date::new(2026, 12, 2).unwrap(),
            jiff::civil::Date::new(2026, 12, 3).unwrap(),
        ];
        for date in dates {
            std::fs::write(daily_log_path(dir.path(), date), "log\n").unwrap();
        }
        let panic_path = dir.path().join("panic.log");
        let notes_path = dir.path().join("notes.txt");
        let decoy_dir = dir.path().join("zeus-2026-11-28.txt");
        std::fs::write(&panic_path, "panic\n").unwrap();
        std::fs::write(&notes_path, "notes\n").unwrap();
        std::fs::create_dir(&decoy_dir).unwrap();

        prune_old_logs(dir.path(), 3);

        assert!(!daily_log_path(dir.path(), dates[0]).exists());
        assert!(!daily_log_path(dir.path(), dates[1]).exists());
        for date in &dates[2..] {
            assert!(daily_log_path(dir.path(), *date).is_file());
        }
        assert!(panic_path.is_file());
        assert!(notes_path.is_file());
        assert!(decoy_dir.is_dir());
    }

    #[test]
    fn sanitize_message_strips_private_data_and_keeps_diagnostics() {
        let input = "fetch https://mmg.whatsapp.net/v/t62/x?oh=1 failed \
                     from 12345@s.whatsapp.net 999@LID 120363@g.us \
                     b@broadcast n@newsletter h@hosted bot@bot c@c.us \
                     oh=sec1 oe=sec2 token=tok access_token=at \
                     apikey=k1 api_key=k2 secret=s1 password=pw \
                     Authorization: Bearer jwt_secret bearer raw_tok \
                     dialed +905551234567 and 20123456789\n\tsecond";
        let expected = "fetch <link> failed from <jid> <jid> <jid> \
                        <jid> <jid> <jid> <jid> <jid> \
                        <redacted> <redacted> <redacted> <redacted> \
                        <redacted> <redacted> <redacted> <redacted> \
                        <redacted> <redacted> <redacted> <redacted> <redacted> \
                        dialed <number> and <number> second";
        let got = sanitize_message(input);
        assert_eq!(got, expected);
        assert!(!got.contains("mmg.whatsapp.net"));
        assert!(!got.contains("12345"));
        assert!(!got.contains("jwt_secret"));
        assert!(!got.contains("raw_tok"));
        assert!(!got.contains("905551234567"));
        assert!(!got.contains("20123456789"));
        assert!(!got.contains('\n'));

        let diag = "decoded 1280x720 in 266 ms at 48000 Hz on 2026-12-03 \
                    via WASAPI ({0.0.0.00000000}.{0e6afbdc-e22c-4ded-be3b-a92a725e1c94}) \
                    status HTTP 410 code 0x00000005";
        assert_eq!(sanitize_message(diag), diag);
    }

    #[test]
    fn sanitize_message_scrubs_spaced_dotted_prefixed_numbers_and_extra_secrets() {
        let input = "call +90 555 123 4567 or +1 800 555 0199 or +1 (800) 555-0199 \
                     and (800) 555 0199 dotted 555.123.4567 +90.555.123.4567 \
                     prefixed phone=905551234567 tel:+905551234567 number=+905551234567 \
                     spaced phone=+90 555 123 4567 \
                     Cookie: sid=1 Set-Cookie: a=b X-API-Key: k1 \
                     session=s1 auth=a1 pass=p1 pwd=p2 sig=s2 signature=s3 \
                     media_key=mk enc_key=ek";
        let got = sanitize_message(input);
        let expected = "call <number> or <number> or <number> \
                        and <number> dotted <number> <number> \
                        prefixed <number> <number> <number> \
                        spaced <number> \
                        <redacted> <redacted> <redacted> <redacted> <redacted> <redacted> \
                        <redacted> <redacted> <redacted> <redacted> <redacted> <redacted> \
                        <redacted> <redacted>";
        assert_eq!(got, expected);

        let safe = "frame 1 2 ports 8080 8443 ip 127.0.0.1 192.168.1.1 192.168.100.254 \
                    version 1.2.2 number=42 delta +1 2 on 2026-12-19";
        assert_eq!(sanitize_message(safe), safe);
    }

    #[test]
    fn streaming_launch_and_rollover_handle_empty_partial_newline_and_lossy_utf8() {
        let dir = tempfile::tempdir().unwrap();
        let day = jiff::civil::Date::new(2026, 12, 19).unwrap();
        let path = daily_log_path(dir.path(), day);

        // Pre-existing empty file starts cleanly without leading blank lines.
        std::fs::write(&path, b"").unwrap();
        drop(open_launch_file(dir.path(), day, DEFAULT_KEEP_DAYS).unwrap());
        let first = std::fs::read_to_string(&path).unwrap();
        assert_eq!(first, "------------1st launch------------\n");

        // Append raw invalid UTF-8 without trailing newline; streaming counter still counts
        // banner #1 and adds "\n\n" before banner #2.
        {
            let mut raw = OpenOptions::new().append(true).open(&path).unwrap();
            raw.write_all(b"partial-\xff-bytes").unwrap();
        }
        drop(open_launch_file(dir.path(), day, DEFAULT_KEEP_DAYS).unwrap());
        let second_bytes = std::fs::read(&path).unwrap();
        let second = String::from_utf8_lossy(&second_bytes);
        assert!(second.contains("partial-\u{fffd}-bytes\n\n------------2nd launch------------\n"));

        // Rollover onto an existing file ending with a newline adds one blank line and keeps
        // the launch count untouched.
        drop(open_rollover_file(dir.path(), day, DEFAULT_KEEP_DAYS).unwrap());
        let third_bytes = std::fs::read(&path).unwrap();
        let third = String::from_utf8_lossy(&third_bytes);
        assert!(third.ends_with(&format!(
            "------------2nd launch------------\n\n{ROLLOVER_BANNER}\n"
        )));
        assert_eq!(count_launches(&third), 2);
    }

    #[test]
    fn log_filter_matches_default_and_verbose_rules() {
        let spec = "warn,zeus=info,fastframe_fonts=info,Client=info,arboard=error";
        let default = LogFilter::parse(spec);
        let worker = "zeus::backend::worker";
        let arboard = "arboard::platform::linux";
        let fonts = "fastframe_fonts::system";
        assert_eq!(default.max_level(), log::LevelFilter::Info);
        assert!(default.matches(log::Level::Info, "zeus"));
        assert!(default.matches(log::Level::Info, worker));
        assert!(!default.matches(log::Level::Debug, worker));
        assert!(!default.matches(log::Level::Info, "zeus_other"));
        assert!(default.matches(log::Level::Warn, "zeus_other"));
        assert!(default.matches(log::Level::Info, fonts));
        assert!(!default.matches(log::Level::Debug, fonts));
        assert!(default.matches(log::Level::Info, "Client/AppState"));
        assert!(default.matches(log::Level::Info, "Client/Message"));
        assert!(!default.matches(log::Level::Info, "AppState"));
        assert!(!default.matches(log::Level::Warn, arboard));
        assert!(default.matches(log::Level::Error, arboard));
        assert!(default.matches(log::Level::Warn, "other"));
        assert!(!default.matches(log::Level::Info, "other"));

        let vspec = "info,zeus=debug,whatsapp_rust=debug,wacore=debug";
        let verbose = LogFilter::parse(vspec);
        let wa = "whatsapp_rust::client";
        assert_eq!(verbose.max_level(), log::LevelFilter::Debug);
        assert!(verbose.matches(log::Level::Warn, arboard));
        assert!(verbose.matches(log::Level::Info, arboard));
        assert!(!verbose.matches(log::Level::Debug, arboard));
        assert!(verbose.matches(log::Level::Debug, "zeus::app"));
        assert!(!verbose.matches(log::Level::Trace, "zeus::app"));
        assert!(verbose.matches(log::Level::Debug, wa));
        assert!(verbose.matches(log::Level::Debug, "wacore::noise"));

        let specific = LogFilter::parse("zeus::backend=debug,zeus=info");
        let worker_lvl = specific.level_for(worker);
        assert_eq!(worker_lvl, log::LevelFilter::Debug);
        assert_eq!(specific.level_for("zeus::ui"), log::LevelFilter::Info);
        let empty = LogFilter::parse("");
        assert_eq!(empty.max_level(), log::LevelFilter::Error);
    }

    #[test]
    fn redactor_and_panic_line_format_without_leaking_payloads() {
        fn summarise(record: &log::Record<'_>, _msg: &str) -> Option<Cow<'static, str>> {
            let msg = "protocol diagnostic (private details omitted)";
            record
                .target()
                .starts_with("Client/")
                .then_some(Cow::Borrowed(msg))
        }

        let now = jiff::Zoned::now();
        let proto = log::Record::builder()
            .level(log::Level::Info)
            .target("Client/Message")
            .args(format_args!("secret 12345@s.whatsapp.net"))
            .build();
        let line = format_record_line(&now, &proto, Some(summarise));
        let omitted = "] protocol diagnostic (private details omitted)\n";
        assert!(!line.contains("12345"));
        assert!(line.ends_with(omitted));

        let normal = log::Record::builder()
            .level(log::Level::Warn)
            .target("zeus::ui")
            .args(format_args!("link https://example.com/a?oh=1"))
            .build();
        let line = format_record_line(&now, &normal, Some(summarise));
        assert!(line.ends_with("] link <link>\n"));

        let location = std::panic::Location::caller();
        let panic_line = format_panic_line(&now, "zeus", Some("worker"), Some(location));
        let panic_tag = " ERROR zeus::panic] panic on thread \"worker\" at ";
        assert_eq!(panic_line.lines().count(), 1);
        assert!(panic_line.contains(panic_tag));
        assert!(panic_line.ends_with(" (payload omitted)\n"));
        let unnamed = format_panic_line(&now, "zeus", None, None);
        let unnamed_tag = "panic on thread \"unnamed\" at unknown location";
        assert!(unnamed.contains(unnamed_tag));
    }
}
