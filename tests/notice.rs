//! The update notice, run on a pseudo-terminal because it is silent elsewhere.
//! `curl` is a stand-in script that logs each call, so nothing touches the
//! network and the tests can count requests.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

mod common;
use common::{on_terminal, pause, Terminal};

const CURRENT: &str = env!("CARGO_PKG_VERSION");
const NOTICE: &str = "A new version of OurTeX is available";
const HOUR: u64 = 60 * 60;
/// What the stand-in `curl` does after logging the call.
const FINDS_99: &str = "echo v99.0.0";
const FAILS: &str = "exit 6";
const HANGS: &str = "exec /bin/sleep 10";

struct Fixture {
    root: PathBuf,
    exe: PathBuf,
}

impl Fixture {
    fn new(name: &str, curl: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("ourtex-notice-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for dir in ["install", "tools", "cache"] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        let exe = root.join("install/ourtex");
        fs::copy(env!("CARGO_BIN_EXE_ourtex"), &exe).unwrap();
        fs::write(root.join("install/.ourtex-install"), "test\n").unwrap();
        fs::write(
            root.join("main.tex"),
            "\\documentclass{article}\\begin{document}x\\end{document}\n",
        )
        .unwrap();

        let f = Fixture { root, exe };
        // `doctor` asks every tool for its version; that is not a request.
        f.tool(
            "curl",
            &format!(
                "[ \"$1\" = --version ] && exit\necho \"$*\" >> '{}'\n{curl}",
                f.root.join("requests").display()
            ),
        );
        f.tool("tar", "exit");
        f.tool(
            "pdflatex",
            &format!(
                "echo run >> '{}'\nfor a; do case $a in -output-directory=*) \
                 echo pdf > \"${{a#*=}}/main.pdf\";; esac; done",
                f.root.join("engine-runs").display()
            ),
        );
        f
    }

    fn tool(&self, name: &str, body: &str) {
        let path = self.root.join("tools").join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        // Wait out another test's fork briefly holding the new file open.
        while Command::new(&path).arg("--version").output().is_err() {
            pause();
        }
        let _ = fs::remove_file(self.root.join("engine-runs"));
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(&self.exe);
        command
            .args(args)
            .current_dir(&self.root)
            .env("PATH", self.root.join("tools"))
            .env("OURTEX_BASE_URL", "https://mirror.invalid")
            .env("OURTEX_CACHE_DIR", self.root.join("cache"))
            .env_remove("OURTEX_NO_UPDATE_CHECK")
            .env_remove("CI");
        command
    }

    /// Run on a terminal; returns the exit code and everything shown.
    fn run(&self, args: &[&str]) -> (Option<i32>, String) {
        let (status, shown) = on_terminal(&mut self.command(args), "");
        (status.code(), shown)
    }

    fn cache_file(&self) -> PathBuf {
        self.root.join("cache/update-check")
    }

    fn cache(&self, hours_ago: u64, latest: &str) {
        let checked = now() - hours_ago * HOUR;
        fs::write(self.cache_file(), format!("{checked}\n{latest}\n")).unwrap();
    }

    fn cached(&self) -> String {
        fs::read_to_string(self.cache_file()).unwrap_or_default()
    }

    fn requests(&self) -> usize {
        lines(&self.root.join("requests"))
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn now() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    now.as_secs()
}

fn lines(path: &Path) -> usize {
    fs::read_to_string(path).unwrap_or_default().lines().count()
}

#[test]
fn shown_last_after_compile_build_and_doctor() {
    let f = Fixture::new("shown", FAILS);
    f.cache(1, "v99.0.0");
    let expected = format!("{NOTICE}: v{CURRENT} -> v99.0.0. Run `ourtex update`.");
    for args in [
        &["compile", "main.tex"][..],
        &["build", "main"],
        &["doctor"],
    ] {
        let (code, shown) = f.run(args);
        assert_eq!(code, Some(0), "{shown}");
        assert_eq!(shown.lines().last(), Some(&*expected), "{shown}");
        assert_eq!(shown.matches(NOTICE).count(), 1, "{shown}");
    }
    assert_eq!(f.requests(), 0);
}

#[test]
fn silent_for_the_same_older_and_pre_release_versions() {
    let f = Fixture::new("not-newer", FAILS);
    for latest in [CURRENT, "v0.1.0", "v99.0.0-rc.1", "", "garbage"] {
        f.cache(1, latest);
        let (_, shown) = f.run(&["doctor"]);
        assert!(!shown.contains(NOTICE), "{latest}: {shown}");
    }
}

#[test]
fn a_looked_up_pre_release_is_not_announced() {
    let f = Fixture::new("pre", "echo v99.0.0-rc.1");
    let (_, shown) = f.run(&["doctor"]);
    assert_eq!(f.requests(), 1);
    assert!(!shown.contains(NOTICE), "{shown}");
}

#[test]
fn asks_the_network_only_every_72_hours() {
    let f = Fixture::new("interval", FINDS_99);
    f.cache(71, CURRENT);
    let (_, shown) = f.run(&["doctor"]);
    assert_eq!(f.requests(), 0);
    assert!(!shown.contains(NOTICE), "{shown}");

    f.cache(73, CURRENT);
    let (_, shown) = f.run(&["doctor"]);
    assert_eq!(f.requests(), 1);
    assert!(shown.contains("v99.0.0"), "{shown}");

    let (_, shown) = f.run(&["doctor"]);
    assert_eq!(f.requests(), 1, "the result was not cached");
    assert!(shown.contains("v99.0.0"), "{shown}");
}

#[test]
fn a_failed_check_is_silent_and_not_retried() {
    let f = Fixture::new("failed", FAILS);
    f.cache(73, "v99.0.0");
    for _ in 0..2 {
        let (code, shown) = f.run(&["compile", "main.tex"]);
        assert_eq!(code, Some(0), "{shown}");
        assert!(!shown.contains("error"), "{shown}");
        // The version seen before the failure still counts.
        assert!(shown.contains("v99.0.0"), "{shown}");
        assert_eq!(f.requests(), 1);
    }
}

#[test]
fn a_hanging_check_costs_at_most_the_timeout() {
    let f = Fixture::new("hang", HANGS);
    let start = Instant::now();
    let (code, shown) = f.run(&["compile", "main.tex"]);
    // The limit is 2 seconds; the rest is room for a busy test machine.
    assert!(start.elapsed() < Duration::from_secs(5), "{shown}");
    assert_eq!(code, Some(0), "{shown}");

    f.run(&["compile", "main.tex"]);
    assert_eq!(f.requests(), 1, "the failure was not cached");
}

#[test]
fn the_exit_code_is_the_commands_own() {
    let f = Fixture::new("exit", FINDS_99);
    let (code, shown) = f.run(&["compile", "missing.tex"]);
    assert_eq!(code, Some(2), "{shown}");
}

#[test]
fn silent_when_switched_off_or_not_applicable() {
    let f = Fixture::new("silent", FINDS_99);
    // Overdue, so that a check would run if anything allowed it.
    f.cache(100, "v99.0.0");
    let before = f.cached();

    for (name, value) in [("CI", "true"), ("OURTEX_NO_UPDATE_CHECK", "1")] {
        let (_, shown) = on_terminal(f.command(&["doctor"]).env(name, value), "");
        assert!(!shown.contains(NOTICE), "{name}: {shown}");
    }

    let piped = f.command(&["doctor"]).output().unwrap();
    assert!(!String::from_utf8_lossy(&piped.stderr).contains(NOTICE));

    for args in [&["engines"][..], &["update", "--version", CURRENT]] {
        let (_, shown) = f.run(args);
        assert!(!shown.contains(NOTICE), "{args:?}: {shown}");
    }

    fs::remove_file(f.root.join("install/.ourtex-install")).unwrap();
    let (_, shown) = f.run(&["doctor"]);
    assert!(!shown.contains(NOTICE), "not a script install: {shown}");

    assert_eq!(f.requests(), 0);
    assert_eq!(f.cached(), before);
}

#[test]
fn a_missing_tool_skips_the_check() {
    for tool in ["curl", "tar"] {
        let f = Fixture::new(&format!("no-{tool}"), FINDS_99);
        fs::remove_file(f.root.join("tools").join(tool)).unwrap();
        let (code, shown) = f.run(&["doctor"]);
        assert_eq!(code, Some(0), "{shown}");
        let row = shown.lines().find(|l| l.contains(&format!(" {tool} ")));
        assert!(row.is_some_and(|l| l.contains("missing")), "{shown}");
        assert!(!shown.contains(NOTICE), "{shown}");
        assert_eq!(f.requests(), 0);
    }
}

#[test]
fn update_check_ignores_a_fresh_cache_and_refreshes_it() {
    let f = Fixture::new("check", FINDS_99);
    f.cache(1, CURRENT);
    let (code, shown) = f.run(&["update", "--check"]);
    assert_eq!(code, Some(0), "{shown}");
    assert!(shown.contains("v99.0.0 is available"), "{shown}");
    assert!(!shown.contains(NOTICE), "{shown}");
    assert_eq!(f.requests(), 1);
    assert!(f.cached().contains("v99.0.0"));
}

#[test]
fn github_lookup_follows_redirects_from_the_cargo_toml_repository() {
    // curl can time out on the release page after the redirect named the tag.
    let f = Fixture::new(
        "github",
        "printf %s https://github.com/new/name/releases/tag/v99.0.0\nexit 28",
    );
    let (code, shown) = on_terminal(
        f.command(&["update", "--check"])
            .env_remove("OURTEX_BASE_URL"),
        "",
    );
    assert!(code.success(), "{shown}");
    assert!(shown.contains("v99.0.0 is available"), "{shown}");
    let request = fs::read_to_string(f.root.join("requests")).unwrap();
    let url = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/latest");
    assert!(request.trim_end().ends_with(url), "{request}");
    assert!(request.contains("-IL -w %{url_effective}"), "{request}");
}

#[test]
fn watch_shows_it_once_at_startup() {
    let f = Fixture::new("watch", FAILS);
    f.cache(1, "v99.0.0");
    let mut terminal = Terminal::spawn(&mut f.command(&["watch", "main.tex"]));
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut edited = false;
    // Without latexmk each build runs the engine twice. Wait for two builds.
    while terminal.shown().matches("Built ").count() < 2 {
        assert!(Instant::now() < deadline, "{}", terminal.shown());
        if !edited && terminal.shown().contains("Built ") {
            // Past the first snapshot, which follows the first build.
            std::thread::sleep(Duration::from_millis(300));
            fs::write(f.root.join("main.tex"), "\\documentclass{book} edited\n").unwrap();
            edited = true;
        }
        pause();
    }
    terminal.child.kill().unwrap();
    let (_, shown) = terminal.wait();
    assert_eq!(shown.matches(NOTICE).count(), 1, "{shown}");
    assert!(
        shown.find(NOTICE) < shown.find("Built "),
        "not at startup: {shown}"
    );
}
