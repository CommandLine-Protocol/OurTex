//! End-to-end tests of the `ourtex` binary. Tests that need a TeX installation
//! skip themselves when the required tool is not on PATH.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn ourtex() -> Command {
    Command::new(env!("CARGO_BIN_EXE_ourtex"))
}

fn have(tool: &str) -> bool {
    Command::new(tool)
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ourtex-test-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn write_doc(dir: &Path, body: &str) -> PathBuf {
    let path = dir.join("main.tex");
    fs::write(
        &path,
        format!("\\documentclass{{article}}\n\\begin{{document}}\n{body}\n\\end{{document}}\n"),
    )
    .unwrap();
    path
}

#[test]
fn prints_version() {
    let out = ourtex().arg("--version").output().unwrap();
    assert!(out.status.success());
    assert!(text(&out).contains("ourtex"));
}

#[test]
fn lists_all_engines() {
    let out = ourtex().arg("engines").output().unwrap();
    assert!(out.status.success());
    let t = text(&out);
    for e in ["pdflatex", "xelatex", "lualatex"] {
        assert!(t.contains(e), "missing {e} in: {t}");
    }
}

#[test]
fn missing_input_exits_with_usage_error() {
    let out = ourtex()
        .args(["compile", "no-such-file.tex"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out).contains("cannot find"));
}

#[test]
fn open_missing_pdf_exits_with_usage_error() {
    let out = ourtex()
        .args(["open", "no-such-file.pdf"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn compiles_with_each_available_engine() {
    for engine in ["pdflatex", "xelatex", "lualatex"] {
        if !have(engine) {
            eprintln!("skipping {engine}: not installed");
            continue;
        }
        let dir = scratch(engine);
        let tex = write_doc(&dir, "Hello from OurTeX.");
        let out = ourtex()
            .args(["compile", tex.to_str().unwrap(), "--engine", engine])
            .output()
            .unwrap();
        assert!(out.status.success(), "{engine} failed: {}", text(&out));
        assert!(dir.join("main.pdf").is_file(), "{engine}: no PDF produced");
    }
}

#[test]
fn reports_file_and_line_for_errors() {
    if !have("pdflatex") {
        return;
    }
    let dir = scratch("errors");
    let tex = write_doc(&dir, "Hello \\undefinedcommand world");
    let out = ourtex()
        .args(["compile", tex.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let t = text(&out);
    assert!(t.contains("main.tex:3:"), "no file:line in: {t}");
    assert!(t.contains("Undefined control sequence"), "{t}");
}

#[test]
fn magic_comment_selects_engine() {
    if !have("xelatex") {
        return;
    }
    let dir = scratch("magic");
    let tex = dir.join("main.tex");
    fs::write(
        &tex,
        "% !TEX program = xelatex\n\\documentclass{article}\n\\begin{document}Hi\\end{document}\n",
    )
    .unwrap();
    let out = ourtex()
        .args(["compile", tex.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("xelatex"));
}

#[test]
fn output_dir_receives_the_pdf() {
    if !have("pdflatex") {
        return;
    }
    let dir = scratch("outdir");
    let tex = write_doc(&dir, "Hi");
    let out_dir = dir.join("build");
    let out = ourtex()
        .args([
            "compile",
            tex.to_str().unwrap(),
            "-o",
            out_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    assert!(out_dir.join("main.pdf").is_file());
}
