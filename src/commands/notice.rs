//! The one-line "a new version is available" notice.
//!
//! At most once per `CHECK_INTERVAL`, a background thread looks up the latest
//! release and stores it in a small cache file. The notice is printed from that
//! file alone. Nothing here may fail a command, so every problem is silent.

use std::env;
use std::fs;
use std::io::IsTerminal;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::update::{self, Version};
use crate::ui;

/// Time between automatic checks, whether or not the last one succeeded.
const CHECK_INTERVAL: Duration = Duration::from_secs(72 * 60 * 60);
/// Longest a check may take, and so the longest it can hold up a command.
const TIMEOUT: Duration = Duration::from_secs(2);
/// Set to 1 to turn off the check and the notice.
const DISABLE_VAR: &str = "OURTEX_NO_UPDATE_CHECK";
/// Keep the cache file here instead of the user's cache directory (testing).
const CACHE_DIR_VAR: &str = "OURTEX_CACHE_DIR";
const CACHE_FILE: &str = "update-check";

pub struct Notice {
    /// Disconnects when the background check ends. `None` if none was due.
    running: Option<Receiver<()>>,
    started: Instant,
}

/// Start a check if one is due. `None` if the notice does not apply to this run.
pub fn start() -> Option<Notice> {
    let disabled = env::var_os(DISABLE_VAR).is_some_and(|v| !v.is_empty() && v != "0");
    if disabled
        || env::var_os("CI").is_some()
        || !std::io::stderr().is_terminal()
        || update::updatable_exe().is_err()
    {
        return None;
    }
    Some(Notice {
        running: Cache::load().is_due(now()).then(check).flatten(),
        started: Instant::now(),
    })
}

fn check() -> Option<Receiver<()>> {
    if update::TOOLS.iter().any(|t| update::locate(t).is_none()) {
        return None;
    }
    // Recorded as failed first, so a check that is cut short is not repeated on
    // every run. If it cannot be recorded, do not check at all.
    record(None)?;
    let (done, running) = mpsc::channel();
    thread::Builder::new()
        .spawn(move || {
            let _done: mpsc::Sender<()> = done;
            if let Ok(latest) = update::latest(update::base_url().as_deref(), TIMEOUT) {
                record(Some(&latest));
            }
        })
        .ok()?;
    Some(running)
}

impl Notice {
    /// Print the notice if the cache names a newer release.
    pub fn show(&self) {
        let current = Version::parse(env!("CARGO_PKG_VERSION"));
        if let (Some(current), Some(latest)) = (current, Cache::load().latest) {
            if latest.is_stable() && latest > current {
                ui::raw_err(format!(
                    "A new version of OurTeX is available: {current} -> {latest}. Run `ourtex update`."
                ));
            }
        }
    }

    /// Give a check that is still running the rest of its time, then show.
    pub fn finish(self) {
        if let Some(running) = &self.running {
            let _ = running.recv_timeout(TIMEOUT.saturating_sub(self.started.elapsed()));
        }
        self.show();
    }
}

/// Remember a check that ended now; `None` means it failed, which keeps the
/// version seen before. Does nothing for installs that cannot update themselves.
pub fn record(latest: Option<&Version>) -> Option<()> {
    update::updatable_exe().ok()?;
    let latest = latest.cloned().or_else(|| Cache::load().latest);
    let cache = Cache {
        checked: Some(now()),
        latest,
    };
    let path = cache_file()?;
    fs::create_dir_all(path.parent()?).ok()?;
    // Renamed into place so that another ourtex never reads half a file.
    let partial = path.with_extension(std::process::id().to_string());
    let saved = fs::write(&partial, cache.to_text()).and_then(|()| fs::rename(&partial, &path));
    if saved.is_err() {
        let _ = fs::remove_file(&partial);
    }
    saved.ok()
}

/// Two lines: the time of the last check in Unix seconds, then the latest
/// version seen (empty if no check has succeeded yet).
#[derive(Debug, Default, PartialEq)]
struct Cache {
    checked: Option<u64>,
    latest: Option<Version>,
}

impl Cache {
    fn load() -> Self {
        cache_file()
            .and_then(|path| fs::read_to_string(path).ok())
            .map(|text| Self::parse(&text))
            .unwrap_or_default()
    }

    fn parse(text: &str) -> Self {
        let mut lines = text.lines();
        Self {
            checked: lines.next().and_then(|l| l.trim().parse().ok()),
            latest: lines.next().and_then(|l| Version::parse(l.trim())),
        }
    }

    fn to_text(&self) -> String {
        let latest = self.latest.as_ref().map(Version::to_string);
        format!(
            "{}\n{}\n",
            self.checked.unwrap_or_default(),
            latest.unwrap_or_default()
        )
    }

    /// A time in the future means the clock was changed, so check again.
    fn is_due(&self, now: u64) -> bool {
        self.checked
            .and_then(|checked| now.checked_sub(checked))
            .is_none_or(|age| age >= CHECK_INTERVAL.as_secs())
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default()
}

fn cache_file() -> Option<PathBuf> {
    // A relative path would scatter cache files over the user's projects.
    let dir = |name| {
        env::var_os(name)
            .map(PathBuf::from)
            .filter(|d| d.is_absolute())
    };
    let parent = if let Some(dir) = dir(CACHE_DIR_VAR) {
        return Some(dir.join(CACHE_FILE));
    } else if cfg!(windows) {
        dir("LOCALAPPDATA")?
    } else if cfg!(target_os = "macos") {
        dir("HOME")?.join("Library/Caches")
    } else {
        dir("XDG_CACHE_HOME").or_else(|| Some(dir("HOME")?.join(".cache")))?
    };
    Some(parent.join("ourtex").join(CACHE_FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_survives_a_round_trip_and_garbage() {
        for text in ["1734567890\nv0.2.1\n", "1734567890\n\n"] {
            assert_eq!(Cache::parse(text).to_text(), text);
        }
        for text in ["", "junk", "junk\n\u{1b}[31mv9.9.9\n"] {
            assert_eq!(Cache::parse(text), Cache::default(), "{text:?}");
        }
    }

    #[test]
    fn checks_are_due_every_72_hours() {
        let now = 1_000_000_000;
        let due = |checked| {
            let cache = Cache {
                checked,
                latest: None,
            };
            cache.is_due(now)
        };
        let hours = |h: u64| Some(now - h * 3600);
        assert!(due(None));
        assert!(!due(hours(0)));
        assert!(!due(hours(71)));
        assert!(due(hours(72)));
        assert!(due(Some(now + 1)), "a check in the future");
    }
}
