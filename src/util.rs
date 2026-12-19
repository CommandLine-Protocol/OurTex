//! Small cross-platform helpers: PATH lookup, tool versions, install hints.

use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Find an executable on `PATH` (handles `PATHEXT` on Windows).
pub fn find_in_path(name: &str) -> Option<PathBuf> {
    let paths = env::var_os("PATH")?;
    let exts: Vec<String> = if cfg!(windows) {
        env::var("PATHEXT")
            .unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into())
            .split(';')
            .filter(|s| !s.is_empty())
            .map(|s| s.to_lowercase())
            .collect()
    } else {
        Vec::new()
    };

    for dir in env::split_paths(&paths) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        if cfg!(windows) {
            for ext in &exts {
                let candidate = dir.join(format!("{name}{ext}"));
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        } else {
            let candidate = dir.join(name);
            if is_executable(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

/// First non-empty line printed by `<tool> <arg>` (usually `--version`).
pub fn tool_version(path: &Path, arg: &str) -> Option<String> {
    let out = Command::new(path)
        .arg(arg)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let bytes = if out.stdout.is_empty() {
        out.stderr
    } else {
        out.stdout
    };
    String::from_utf8_lossy(&bytes)
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(str::to_string)
}

/// Make a path absolute without touching the filesystem or adding `\\?\` on Windows.
pub fn absolute(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else if path == Path::new(".") {
        env::current_dir().unwrap_or_else(|_| path.to_path_buf())
    } else {
        env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    }
}

/// Directory containing `path`, or `.` for a bare file name.
pub fn parent_or_dot(path: &Path) -> PathBuf {
    match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

/// Platform-specific advice for installing a TeX distribution.
pub fn install_hint() -> String {
    let body = if cfg!(target_os = "windows") {
        "Install TeX Live: https://tug.org/texlive/windows.html\n\
         (Run install-tl-windows.exe; afterwards open a new terminal so PATH is refreshed.)"
    } else if cfg!(target_os = "macos") {
        "Install MacTeX with Homebrew:  brew install --cask mactex-no-gui\n\
         (Or download it from https://tug.org/mactex/. Open a new terminal afterwards.)"
    } else {
        "Install TeX Live with your package manager, for example:\n\
         Debian/Ubuntu:  sudo apt install texlive-full latexmk\n\
         Fedora:         sudo dnf install texlive-scheme-full latexmk\n\
         Arch:           sudo pacman -S texlive texlive-langextra\n\
         Or use the official installer: https://tug.org/texlive/"
    };
    format!("{body}\nThen run `ourtex doctor` to verify the installation.")
}
