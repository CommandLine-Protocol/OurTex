//! `ourtex update`: replace the running binary with a verified release.
//!
//! This is the only part of OurTeX that uses the network, and only when asked.
//! Downloads go through the system `curl` and `tar`, so no TLS stack is linked in.

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use sha2::{Digest, Sha256};

use crate::error::{Error, Result};
use crate::ui;

const REPO: &str = "CommandLine-Protocol/OurTex";
/// Written beside the binary by `install.sh` / `install.ps1`.
const MARKER: &str = ".ourtex-install";
/// Download release files from here instead of GitHub (mirrors, testing).
const BASE_URL_VAR: &str = "OURTEX_BASE_URL";
const EXE: &str = if cfg!(windows) {
    "ourtex.exe"
} else {
    "ourtex"
};
/// Newest release that has no `update` command.
const LAST_WITHOUT_UPDATE: Version = Version {
    core: (0, 1, 1),
    pre: None,
};

pub fn run(check: bool, requested: Option<&str>) -> Result<()> {
    let current = Version::parse(env!("CARGO_PKG_VERSION"))
        .ok_or_else(|| Error::failed("this build has an unreadable version number"))?;
    let requested = match requested {
        Some(text) => Some(Version::parse(text).ok_or_else(|| {
            Error::usage(format!("not a version: {text}"))
                .with_hint("Use a release tag such as v0.1.1.")
        })?),
        None => None,
    };

    // Refuse before touching the network.
    let exe = if check { None } else { Some(updatable_exe()?) };

    let base = env::var(BASE_URL_VAR).ok().filter(|b| !b.is_empty());
    if let Some(base) = &base {
        ui::warn(format!(
            "{BASE_URL_VAR} is set; using {base} instead of GitHub"
        ));
    }

    let target = match &requested {
        Some(v) => v.clone(),
        None => latest(base.as_deref())?,
    };

    let Some(exe) = exe else {
        if target > current {
            ui::info(format!(
                "ourtex {target} is available (you have {current}). Run `ourtex update` to install it."
            ));
        } else {
            ui::success(format!("ourtex {current} is up to date"));
        }
        return Ok(());
    };

    // Only an explicit `--version` may go backwards.
    if target == current || (requested.is_none() && target < current) {
        ui::success(format!("ourtex {current} is up to date"));
        return Ok(());
    }

    if target < current && target <= LAST_WITHOUT_UPDATE {
        ui::warn(format!(
            "ourtex {target} has no `update` command; you will need the install script to upgrade again"
        ));
    }
    confirm(&format!(
        "Are you sure you want to replace ourtex {current} with {target} at {}?",
        exe.display()
    ))?;

    install(&exe, &target, base.as_deref())?;
    ui::success(format!("Updated ourtex {current} -> {target}"));
    Ok(())
}

fn confirm(question: &str) -> Result<()> {
    print!("{question} [y/N] ");
    io::stdout().flush()?;
    let mut answer = String::new();
    io::stdin().lock().read_line(&mut answer)?;
    if !answer.ends_with('\n') {
        println!();
    }
    match answer.trim().to_ascii_lowercase().as_str() {
        "y" | "yes" => Ok(()),
        _ => Err(Error::failed("update cancelled; nothing was changed")),
    }
}

// ---- which install is this? -------------------------------------------------

/// The running binary, if it is one we are allowed to replace.
fn updatable_exe() -> Result<PathBuf> {
    let exe = plain(env::current_exe()?.canonicalize()?);
    let dir = exe
        .parent()
        .ok_or_else(|| Error::failed("cannot tell where ourtex is installed"))?;

    if installed_by_cargo(dir) {
        return Err(
            Error::usage("this ourtex was installed with `cargo install`").with_hint(format!(
                "Update it with:  cargo install --git https://github.com/{REPO} --force"
            )),
        );
    }

    let is_default = default_install_dir()
        .and_then(|d| d.canonicalize().ok())
        .map(plain)
        .is_some_and(|d| d == dir);
    if dir.join(MARKER).is_file() || is_default {
        return Ok(exe);
    }

    Err(Error::usage(format!(
        "not updating {}: it was not installed by the OurTeX install script",
        exe.display()
    ))
    .with_hint(format!(
        "If a package manager installed it, update it there.\n\
         Otherwise run the install script with OURTEX_INSTALL_DIR={}",
        dir.display()
    )))
}

/// Cargo records what it installed in `.crates.toml`, one level above `bin`.
fn installed_by_cargo(dir: &Path) -> bool {
    dir.parent()
        .and_then(|root| fs::read_to_string(root.join(".crates.toml")).ok())
        .is_some_and(|list| list.lines().any(|l| l.starts_with("\"ourtex ")))
}

/// Where the install scripts put the binary unless told otherwise.
fn default_install_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join(r"Programs\OurTeX\bin"))
    } else {
        env::var_os("HOME").map(|d| PathBuf::from(d).join(".local/bin"))
    }
}

/// Drop the `\\?\` prefix that `canonicalize` adds on Windows, which child
/// processes such as `tar` do not all accept.
fn plain(path: PathBuf) -> PathBuf {
    if !cfg!(windows) {
        return path;
    }
    let text = path.to_string_lossy();
    if let Some(share) = text.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{share}"))
    } else if let Some(rest) = text.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path
    }
}

// ---- finding and fetching releases ------------------------------------------

/// A system tool. Windows ships `curl` and `tar` in System32; a `tar` found on
/// `PATH` there may be GNU tar, which cannot read zip files.
fn tool(name: &str) -> Command {
    if cfg!(windows) {
        if let Some(root) = env::var_os("SystemRoot") {
            let path = PathBuf::from(root)
                .join("System32")
                .join(format!("{name}.exe"));
            if path.is_file() {
                return Command::new(path);
            }
        }
    }
    Command::new(name)
}

/// Run a tool to completion and return its standard output.
fn capture(mut command: Command, name: &str, what: &str) -> Result<String> {
    let out = command
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Error::missing(format!("cannot run {name}: {e}")))?;
    if !out.status.success() {
        let mut error = Error::failed(format!("{what} failed"));
        let detail = String::from_utf8_lossy(&out.stderr).trim().to_string();
        if !detail.is_empty() {
            error = error.with_hint(detail);
        }
        return Err(error);
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn curl(mirror: bool) -> Command {
    let mut command = tool("curl");
    command.args(["-fsS", "--connect-timeout", "20", "--max-time", "600"]);
    if !mirror {
        command.args(["--proto", "=https"]);
    }
    command
}

/// The newest release. GitHub redirects `releases/latest` to its tag, which
/// avoids the API's rate limit. A mirror states it in a `VERSION` file.
fn latest(base: Option<&str>) -> Result<Version> {
    let what = "looking up the latest release";
    let found = match base {
        Some(base) => {
            let mut command = curl(true);
            command.arg("-L").arg(format!("{base}/VERSION"));
            capture(command, "curl", what)?
        }
        None => {
            let mut command = curl(false);
            command
                .args(["-o", if cfg!(windows) { "NUL" } else { "/dev/null" }])
                .args(["-w", "%{redirect_url}"])
                .arg(format!("https://github.com/{REPO}/releases/latest"));
            let url = capture(command, "curl", what)?;
            url.split_once("/releases/tag/")
                .map(|(_, tag)| tag.to_string())
                .unwrap_or_default()
        }
    };
    Version::parse(found.trim())
        .ok_or_else(|| Error::failed(format!("{what} failed: no version found")))
}

fn download(url: &str, to: &Path, mirror: bool) -> Result<()> {
    let mut command = curl(mirror);
    command.arg("-L").arg("-o").arg(to).arg(url);
    capture(command, "curl", &format!("download of {url}")).map(|_| ())
}

/// Release archive for this platform, without its extension.
fn asset_name() -> Result<&'static str> {
    match (env::consts::OS, env::consts::ARCH) {
        ("linux", "x86_64") => Ok("ourtex-linux-x86_64"),
        ("macos", "x86_64") => Ok("ourtex-macos-x86_64"),
        ("macos", "aarch64") => Ok("ourtex-macos-aarch64"),
        // Windows on ARM runs the x86_64 build under emulation.
        ("windows", _) => Ok("ourtex-windows-x86_64"),
        (os, arch) => Err(
            Error::usage(format!("no prebuilt binary for {os}/{arch}")).with_hint(format!(
                "Build from source:  cargo install --git https://github.com/{REPO}"
            )),
        ),
    }
}

// ---- verify and replace -----------------------------------------------------

/// A scratch directory that is removed however the update ends.
struct Staging(PathBuf);

impl Drop for Staging {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn install(exe: &Path, target: &Version, base: Option<&str>) -> Result<()> {
    let name = asset_name()?;
    let ext = if cfg!(windows) { "zip" } else { "tar.gz" };
    let archive = format!("{name}.{ext}");
    let dir = exe
        .parent()
        .ok_or_else(|| Error::failed("cannot tell where ourtex is installed"))?;

    remove_old_binaries(dir);

    // Staged beside the target so the final rename stays on one filesystem.
    let staging = Staging(dir.join(format!(".ourtex-update-{}", std::process::id())));
    fs::create_dir(&staging.0).map_err(|e| {
        Error::failed(format!("cannot write to {}: {e}", dir.display()))
            .with_hint("Update OurTeX the same way you installed it.")
    })?;

    let url = match base {
        Some(base) => base.to_string(),
        None => format!("https://github.com/{REPO}/releases/download/{target}"),
    };
    let archive_path = staging.0.join(&archive);
    let sums_path = staging.0.join("SHA256SUMS");
    ui::step(format!("Downloading {archive} ({target})"));
    download(&format!("{url}/{archive}"), &archive_path, base.is_some())?;
    download(&format!("{url}/SHA256SUMS"), &sums_path, base.is_some())?;

    verify(&archive_path, &fs::read_to_string(&sums_path)?, &archive)?;

    // Relative names: some `tar` builds read `C:` as a remote host.
    let mut tar = tool("tar");
    tar.current_dir(&staging.0)
        .args([OsStr::new("-xf"), OsStr::new(&archive)]);
    capture(tar, "tar", &format!("unpacking {archive}"))?;

    let new = staging.0.join(name).join(EXE);
    if !new.is_file() {
        return Err(Error::failed(format!("{archive} did not contain {EXE}")));
    }
    make_executable(&new)?;

    let mut probe = Command::new(&new);
    probe.arg("--version");
    let reported = capture(probe, EXE, "running the downloaded ourtex")?;
    let expected = target.to_string();
    if reported.trim() != format!("ourtex {}", expected.trim_start_matches('v')) {
        return Err(Error::failed(format!(
            "expected ourtex {target}, but the download reports `{}`; nothing was changed",
            reported.trim()
        )));
    }

    replace(&new, exe)
}

fn verify(archive: &Path, sums: &str, name: &str) -> Result<()> {
    let expected = sums
        .lines()
        .filter_map(|line| line.split_once(char::is_whitespace))
        .find(|(_, file)| file.trim_start().trim_start_matches('*') == name)
        .map(|(hash, _)| hash.to_ascii_lowercase())
        .ok_or_else(|| Error::failed(format!("no checksum listed for {name}")))?;
    let actual = format!("{:x}", Sha256::digest(fs::read(archive)?));
    if expected != actual {
        return Err(
            Error::failed(format!("checksum mismatch for {name}; nothing was changed"))
                .with_hint(format!("expected: {expected}\nactual:   {actual}")),
        );
    }
    ui::success("Checksum OK");
    Ok(())
}

#[cfg(unix)]
fn make_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
    Ok(())
}

#[cfg(not(unix))]
fn make_executable(_: &Path) -> Result<()> {
    Ok(())
}

/// Atomic on Unix; the running process keeps its old file.
#[cfg(not(windows))]
fn replace(new: &Path, exe: &Path) -> Result<()> {
    fs::rename(new, exe)?;
    Ok(())
}

/// Windows will not overwrite a running executable, but will rename it.
#[cfg(windows)]
fn replace(new: &Path, exe: &Path) -> Result<()> {
    let old = exe.with_file_name(format!("{EXE}.old-{}", std::process::id()));
    fs::rename(exe, &old)?;
    if let Err(e) = fs::rename(new, exe) {
        fs::rename(&old, exe).map_err(|_| {
            Error::failed(format!("update failed: {e}"))
                .with_hint(format!("Rename {} back to {EXE}.", old.display()))
        })?;
        return Err(e.into());
    }
    Ok(())
}

/// Delete binaries that an earlier update could not remove while they ran.
fn remove_old_binaries(dir: &Path) {
    let prefix = format!("{EXE}.old-");
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.file_name().to_string_lossy().starts_with(&prefix) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

// ---- versions ---------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
struct Version {
    core: (u64, u64, u64),
    pre: Option<String>,
}

impl Version {
    /// `v1.2.3` or `1.2.3`, with an optional `-rc.1` style suffix. Strict,
    /// because the result goes into a download URL.
    fn parse(text: &str) -> Option<Self> {
        let text = text.strip_prefix('v').unwrap_or(text);
        let (core, pre) = match text.split_once('-') {
            Some((core, pre)) => (core, Some(pre)),
            None => (text, None),
        };
        if pre.is_some_and(|p| {
            p.is_empty()
                || !p
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        }) {
            return None;
        }
        let mut parts = core.split('.').map(|p| {
            p.bytes()
                .all(|b| b.is_ascii_digit())
                .then(|| p.parse().ok())
                .flatten()
        });
        let core = (parts.next()??, parts.next()??, parts.next()??);
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            core,
            pre: pre.map(str::to_string),
        })
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        // A pre-release sorts before the release with the same number.
        let key = |v: &Self| (v.core, v.pre.is_none(), v.pre.clone());
        key(self).cmp(&key(other))
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (major, minor, patch) = self.core;
        write!(f, "v{major}.{minor}.{patch}")?;
        match &self.pre {
            Some(pre) => write!(f, "-{pre}"),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Version;

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn versions_parse_and_order() {
        assert_eq!(v("v0.1.1"), v("0.1.1"));
        assert_eq!(v("1.0.0-rc.1").to_string(), "v1.0.0-rc.1");
        assert!(v("0.10.0") > v("0.9.9"));
        assert!(v("1.0.0-rc.1") < v("1.0.0"));
        for bad in [
            "",
            "1.2",
            "1.2.3.4",
            "v1.2.x",
            "1.2.+3",
            "1.2.3-",
            "1.2.3-a/..",
        ] {
            assert!(Version::parse(bad).is_none(), "accepted {bad:?}");
        }
    }
}
