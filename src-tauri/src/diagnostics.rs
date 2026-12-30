use log::{
    LevelFilter, Log, Metadata, Record,
    kv::{Error, Key, Value, VisitSource},
};
use std::{
    env,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::{SystemTime, UNIX_EPOCH},
};

static LOGGER: OnceLock<Logger> = OnceLock::new();

struct Logger {
    version: String,
    forced: bool,
    file: Mutex<Sink>,
}

struct Sink {
    path: PathBuf,
    writes: u8,
}

pub fn install(
    log_directory: &Path,
    version: String,
    debug: bool,
) -> Result<(), log::SetLoggerError> {
    let logger = LOGGER.get_or_init(|| Logger {
        version,
        forced: ["TCO_DEBUG", "TCO_VERBOSE"]
            .iter()
            .filter_map(env::var_os)
            .any(|s| enabled_flag(&s.to_string_lossy()))
            || env::args_os().skip(1).any(|arg| {
                ["--tco-debug", "--debug", "--verbose"]
                    .iter()
                    .any(|flag| arg == *flag)
            }),
        file: Mutex::new(Sink {
            path: log_directory.join("main.log"),
            writes: 0,
        }),
    });
    log::set_logger(logger)?;
    set_debug(debug);
    std::panic::set_hook(Box::new(|_| log::error!("panic")));
    Ok(())
}

fn enabled_flag(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on" | "verbose" | "debug"
    )
}

pub fn set_debug(debug: bool) {
    log::set_max_level(
        if debug || LOGGER.get().is_some_and(|logger| logger.forced) {
            LevelFilter::Debug
        } else {
            LevelFilter::Info
        },
    );
}

impl Log for Logger {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.level() <= log::max_level()
            && metadata.target().split("::").next() == Some(env!("CARGO_CRATE_NAME"))
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let component = record
            .target()
            .split("::")
            .nth(1)
            .filter(|name| {
                matches!(
                    *name,
                    "account"
                        | "bridge"
                        | "chat"
                        | "desktop"
                        | "diagnostics"
                        | "lifecycle"
                        | "platform"
                        | "relay"
                        | "session"
                        | "settings"
                        | "storage"
                        | "window"
                )
            })
            .unwrap_or("app");
        let redacted;
        let event = match (record.args().as_str(), record.line()) {
            (Some(message), _) => message,
            (None, Some(line)) => {
                redacted = format!("redacted line={line}");
                &redacted
            }
            (None, None) => "redacted",
        };
        let mut fields = Fields(String::new());
        let _ = record.key_values().visit(&mut fields);
        let time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let line = format!(
            "{} {} {component} {event}{} {} {}\n",
            timestamp(time.as_millis() as u64),
            record.level(),
            fields.0,
            self.version,
            env::consts::OS
        );
        let _ = io::stderr().write_all(line.as_bytes());
        if let Ok(mut sink) = self.file.lock() {
            let _ = sink.append(line.as_bytes());
        }
    }

    fn flush(&self) {}
}

/// Values with these names never carry secrets, names or paths.
struct Fields(String);

impl<'kvs> VisitSource<'kvs> for Fields {
    fn visit_pair(&mut self, key: Key<'kvs>, value: Value<'kvs>) -> Result<(), Error> {
        let is_allowed = matches!(
            key.as_str(),
            "commit"
                | "error"
                | "kind"
                | "owner"
                | "phase"
                | "players"
                | "running"
                | "runtime"
                | "source"
                | "window"
                | "world"
        );
        if is_allowed {
            self.0.push_str(&format!(" {key}={value}"));
        }
        Ok(())
    }
}

impl Sink {
    fn append(&mut self, line: &[u8]) -> io::Result<()> {
        if self.writes == 0 {
            if let Some(parent) = self.path.parent() {
                fs::create_dir_all(parent)?;
            }
            if fs::metadata(&self.path).is_ok_and(|m| m.len() > 2_097_152)
                && fs::rename(&self.path, self.path.with_extension("log.1")).is_err()
            {
                OpenOptions::new()
                    .write(true)
                    .truncate(true)
                    .open(&self.path)?;
            }
        }
        let mut options = OpenOptions::new();
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        options
            .create(true)
            .append(true)
            .open(&self.path)?
            .write_all(line)?;
        self.writes = (self.writes + 1) % 50;
        Ok(())
    }
}

fn timestamp(ms: u64) -> String {
    // Gregorian cycles starting in March put the leap day last.
    let days = ms / 86_400_000 + 719468;
    let day = days % 146097;
    let year = (day - day / 1460 + day / 36524 - day / 146096) / 365;
    let ordinal = day - (365 * year + year / 4 - year / 100);
    let march = (5 * ordinal + 2) / 153;
    let d = ordinal - (153 * march + 2) / 5 + 1;
    let m = (march + 2) % 12 + 1;
    let y = year + days / 146097 * 400 + u64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z",
        ms / 3600000 % 24,
        ms / 60000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maximum_verbosity_never_formats_payloads() {
        let dir = env::temp_dir().join(format!("tco-log-{}", rand::random::<u64>()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("main.log");
        fs::File::create(&path).unwrap().set_len(2_097_153).unwrap();
        let logger = Logger {
            version: String::from("1.0.0"),
            forced: true,
            file: Mutex::new(Sink {
                path: path.clone(),
                writes: 0,
            }),
        };
        let old = log::max_level();
        log::set_max_level(LevelFilter::Trace);
        let token = String::from("synthetic-sensitive-value");
        let renewed = String::from("synthetic-renewed-value");
        for target in [
            "tungstenite",
            "text_chat_overlay::relay",
            "text_chat_overlay::synthetic-sensitive-value",
        ] {
            logger.log(
                &Record::builder()
                    .target(target)
                    .line(Some(123))
                    .level(log::Level::Trace)
                    .args(format_args!("token={token} newAuthToken={renewed}"))
                    .build(),
            );
        }
        logger.log(
            &Record::builder()
                .target("text_chat_overlay::desktop")
                .level(log::Level::Warn)
                .args(format_args!("tray unavailable"))
                .key_values(&[("error", "Denied"), ("token", token.as_str())])
                .build(),
        );
        log::set_max_level(old);
        let content = fs::read_to_string(&path).unwrap();
        assert_eq!(content.lines().count(), 3);
        assert_eq!(content.matches("redacted line=123").count(), 2);
        assert!(content.contains("desktop tray unavailable error=Denied "));
        assert!(!content.contains(&token) && !content.contains(&renewed));
        assert!(path.with_extension("log.1").exists());
        fs::remove_dir_all(dir).unwrap();
        assert_eq!(timestamp(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(timestamp(951782400000), "2000-02-29T00:00:00.000Z");
    }
}

#[cfg(all(feature = "perf-probes", feature = "prod"))]
compile_error!("perf-probes is Dev only");

#[cfg(all(feature = "perf-probes", feature = "desktop", not(feature = "prod")))]
pub mod performance;
