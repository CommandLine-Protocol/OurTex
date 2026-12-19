//! `ourtex update` against a local test release. Nothing touches the network:
//! `OURTEX_BASE_URL` points at a directory through a `file://` URL.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use sha2::{Digest, Sha256};

const EXE: &str = if cfg!(windows) {
    "ourtex.exe"
} else {
    "ourtex"
};
const ASSET: &str = if cfg!(windows) {
    "ourtex-windows-x86_64"
} else if cfg!(target_os = "linux") {
    "ourtex-linux-x86_64"
} else if cfg!(target_arch = "aarch64") {
    "ourtex-macos-aarch64"
} else {
    "ourtex-macos-x86_64"
};
const NEW: &str = "99.0.0";

/// A copy of ourtex in its own install directory, plus a release to update to.
struct Fixture {
    root: PathBuf,
    exe: PathBuf,
    release: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("ourtex-up-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let bin = root.join("install/bin");
        let release = root.join("release");
        fs::create_dir_all(&bin).unwrap();
        fs::create_dir_all(&release).unwrap();
        let exe = bin.join(EXE);
        fs::copy(env!("CARGO_BIN_EXE_ourtex"), &exe).unwrap();
        fs::write(bin.join(".ourtex-install"), "test\n").unwrap();
        Fixture { root, exe, release }
    }

    /// Publish a stand-in binary that only reports `version`.
    fn publish(&self, version: &str) {
        let pkg = self.release.join(ASSET);
        fs::create_dir_all(&pkg).unwrap();
        let source = self.root.join("fake.rs");
        fs::write(
            &source,
            format!("fn main() {{ println!(\"ourtex {version}\"); }}"),
        )
        .unwrap();
        let built = Command::new("rustc")
            .arg(&source)
            .arg("-o")
            .arg(pkg.join(EXE))
            .status()
            .unwrap();
        assert!(built.success());

        let (archive, mut tar) = if cfg!(windows) {
            let archive = format!("{ASSET}.zip");
            let root = std::env::var("SystemRoot").unwrap();
            let mut tar = Command::new(format!(r"{root}\System32\tar.exe"));
            tar.args(["-a", "-cf", &archive, ASSET]);
            (archive, tar)
        } else {
            let archive = format!("{ASSET}.tar.gz");
            let mut tar = Command::new("tar");
            tar.args(["-czf", &archive, ASSET]);
            (archive, tar)
        };
        assert!(tar.current_dir(&self.release).status().unwrap().success());

        let hash = Sha256::digest(fs::read(self.release.join(&archive)).unwrap());
        fs::write(
            self.release.join("SHA256SUMS"),
            format!("{hash:x}  {archive}\n"),
        )
        .unwrap();
        fs::write(self.release.join("VERSION"), format!("v{version}\n")).unwrap();
    }

    fn url(&self) -> String {
        let path = self.release.to_str().unwrap().replace('\\', "/");
        format!("file:///{}", path.trim_start_matches('/'))
    }

    fn run(&self, args: &[&str], answer: &str) -> Output {
        let mut command = Command::new(&self.exe);
        command
            .arg("update")
            .args(args)
            .env("OURTEX_BASE_URL", self.url())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // Another test forking while we copied the binary can briefly leave it "busy".
        let mut child = loop {
            match command.spawn() {
                Err(e) if e.kind() == ErrorKind::ExecutableFileBusy => {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                other => break other.unwrap(),
            }
        };
        // Ignore a broken pipe: refusals exit without reading the answer.
        let _ = child.stdin.take().unwrap().write_all(answer.as_bytes());
        child.wait_with_output().unwrap()
    }

    fn unchanged(&self) -> bool {
        fs::read(&self.exe).unwrap() == fs::read(env!("CARGO_BIN_EXE_ourtex")).unwrap()
    }

    fn version(&self) -> String {
        let out = Command::new(&self.exe).arg("--version").output().unwrap();
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn leftovers(dir: &Path) -> usize {
    fs::read_dir(dir)
        .unwrap()
        .filter(|e| {
            let name = e.as_ref().unwrap().file_name();
            name.to_string_lossy().starts_with(".ourtex-update-")
        })
        .count()
}

#[test]
fn check_reports_and_changes_nothing() {
    let f = Fixture::new("check");
    f.publish(NEW);
    let out = f.run(&["--check"], "");
    assert!(out.status.success(), "{}", text(&out));
    assert!(
        text(&out).contains("v99.0.0 is available"),
        "{}",
        text(&out)
    );
    assert!(!text(&out).contains("Are you sure"));
    assert!(f.unchanged());
}

#[test]
fn updates_after_yes() {
    let f = Fixture::new("yes");
    f.publish(NEW);
    let out = f.run(&[], "y\n");
    assert!(out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("Are you sure"));
    assert_eq!(f.version(), format!("ourtex {NEW}"));
    assert_eq!(leftovers(f.exe.parent().unwrap()), 0);
}

#[test]
fn anything_but_yes_cancels() {
    let f = Fixture::new("no");
    f.publish(NEW);
    for answer in ["", "\n", "n\n", "sure\n"] {
        let out = f.run(&[], answer);
        assert_eq!(out.status.code(), Some(1), "{answer:?}: {}", text(&out));
        assert!(text(&out).contains("cancelled"), "{}", text(&out));
        assert!(f.unchanged());
    }
}

#[test]
fn installs_a_requested_older_version() {
    let f = Fixture::new("older");
    f.publish("0.1.0");
    // A plain update never downgrades.
    let out = f.run(&[], "y\n");
    assert!(text(&out).contains("up to date"), "{}", text(&out));
    assert!(f.unchanged());

    let out = f.run(&["--version", "v0.1.0"], "y\n");
    assert!(out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("has no `update` command"));
    assert_eq!(f.version(), "ourtex 0.1.0");
}

#[test]
fn current_version_asks_nothing() {
    let f = Fixture::new("current");
    let out = f.run(&["--version", env!("CARGO_PKG_VERSION")], "");
    assert!(out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("up to date"));
    assert!(!text(&out).contains("Are you sure"));
}

#[test]
fn checksum_mismatch_keeps_the_old_binary() {
    let f = Fixture::new("checksum");
    f.publish(NEW);
    let sums = fs::read_to_string(f.release.join("SHA256SUMS")).unwrap();
    let (_, file) = sums.split_once(' ').unwrap();
    fs::write(
        f.release.join("SHA256SUMS"),
        format!("{} {file}", "0".repeat(64)),
    )
    .unwrap();
    let out = f.run(&[], "y\n");
    assert_eq!(out.status.code(), Some(1));
    assert!(text(&out).contains("checksum mismatch"), "{}", text(&out));
    assert!(f.unchanged());
    assert_eq!(leftovers(f.exe.parent().unwrap()), 0);
}

#[test]
fn failed_download_keeps_the_old_binary() {
    let f = Fixture::new("offline");
    let out = f.run(&["--version", "v99.0.0"], "y\n");
    assert_eq!(out.status.code(), Some(1));
    assert!(text(&out).contains("download of"), "{}", text(&out));
    assert!(f.unchanged());
    assert_eq!(leftovers(f.exe.parent().unwrap()), 0);

    let out = f.run(&["--check"], "");
    assert_eq!(out.status.code(), Some(1));
    assert!(text(&out).contains("looking up"), "{}", text(&out));
}

#[test]
fn wrong_version_in_the_archive_is_rejected() {
    let f = Fixture::new("wrong");
    f.publish(NEW);
    let out = f.run(&["--version", "v98.0.0"], "y\n");
    assert_eq!(out.status.code(), Some(1));
    assert!(
        text(&out).contains("expected ourtex v98.0.0"),
        "{}",
        text(&out)
    );
    assert!(f.unchanged());
}

#[test]
fn rejects_a_malformed_version() {
    let f = Fixture::new("malformed");
    let out = f.run(&["--version", "latest"], "y\n");
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out).contains("not a version"));
}

#[test]
fn refuses_unrecognised_installs() {
    let f = Fixture::new("unknown");
    f.publish(NEW);
    fs::remove_file(f.exe.with_file_name(".ourtex-install")).unwrap();
    let out = f.run(&[], "y\n");
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out).contains("not installed by"), "{}", text(&out));
    assert!(f.unchanged());
}

#[test]
fn refuses_cargo_installs() {
    let f = Fixture::new("cargo");
    f.publish(NEW);
    fs::write(
        f.root.join("install/.crates.toml"),
        "[v1]\n\"ourtex 0.1.1 (git+https://example.invalid)\" = [\"ourtex\"]\n",
    )
    .unwrap();
    let out = f.run(&[], "y\n");
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out).contains("cargo install --git"), "{}", text(&out));
    assert!(f.unchanged());
}
