//! Tiny terminal output helpers (no dependencies). Colour is used only on real
//! terminals and respects `NO_COLOR`.

use std::io::IsTerminal;

fn colour_enabled(is_tty: bool) -> bool {
    if !is_tty || std::env::var_os("NO_COLOR").is_some() {
        return false;
    }
    // Legacy Windows consoles do not understand ANSI escapes; Windows Terminal does.
    !cfg!(windows) || std::env::var_os("WT_SESSION").is_some()
}

fn paint(code: &str, text: &str, is_tty: bool) -> String {
    if colour_enabled(is_tty) {
        format!("\x1b[{code}m{text}\x1b[0m")
    } else {
        text.to_string()
    }
}

fn out(code: &str, text: &str) -> String {
    paint(code, text, std::io::stdout().is_terminal())
}

fn err(code: &str, text: &str) -> String {
    paint(code, text, std::io::stderr().is_terminal())
}

/// Progress line on stdout.
pub fn step(msg: impl AsRef<str>) {
    println!("{} {}", out("1;34", "=>"), msg.as_ref());
}

/// Plain informational line on stdout.
pub fn info(msg: impl AsRef<str>) {
    println!("{}", msg.as_ref());
}

/// Success line on stdout.
pub fn success(msg: impl AsRef<str>) {
    println!("{} {}", out("1;32", "ok"), msg.as_ref());
}

/// Warning line on stderr.
pub fn warn(msg: impl AsRef<str>) {
    eprintln!("{} {}", err("1;33", "warning:"), msg.as_ref());
}

/// Error line on stderr.
pub fn error(msg: impl AsRef<str>) {
    eprintln!("{} {}", err("1;31", "error:"), msg.as_ref());
}

/// Hint line (possibly multi-line) on stderr.
pub fn hint(msg: impl AsRef<str>) {
    let mut lines = msg.as_ref().lines();
    if let Some(first) = lines.next() {
        eprintln!("{} {}", err("1;36", "hint:"), first);
        for line in lines {
            eprintln!("      {line}");
        }
    }
}

/// Raw line on stderr (used for compiler diagnostics, which must stay
/// `file:line: message` so editors can parse them).
pub fn raw_err(msg: impl AsRef<str>) {
    eprintln!("{}", msg.as_ref());
}

pub fn status_ok(s: &str) -> String {
    out("32", s)
}

pub fn status_bad(s: &str) -> String {
    out("31", s)
}

pub fn status_warn(s: &str) -> String {
    out("33", s)
}

pub fn dim(s: &str) -> String {
    out("2", s)
}
