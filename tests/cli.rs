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

fn dir_entries(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn find_temp_dirs_for_stem(stem: &str) -> Vec<PathBuf> {
    let suffix = format!("-{stem}");
    fs::read_dir(std::env::temp_dir())
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.is_dir()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| {
                        n.starts_with("ourtex-")
                            && !n.starts_with("ourtex-test-")
                            && n.ends_with(&suffix)
                    })
                    .unwrap_or(false)
        })
        .collect()
}

fn write_named_doc(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(
        &path,
        format!("\\documentclass{{article}}\n\\begin{{document}}\n{body}\n\\end{{document}}\n"),
    )
    .unwrap();
    path
}

fn locate_tool(tool: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&paths) {
        let candidate = if cfg!(windows) {
            dir.join(format!("{tool}.exe"))
        } else {
            dir.join(tool)
        };
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

#[test]
fn default_build_layout_and_rebuild() {
    if !have("pdflatex") {
        return;
    }
    let dir = scratch("default-layout");
    let tex = write_doc(&dir, "Hello layout.");

    let out = ourtex()
        .args(["compile", tex.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(dir_entries(&dir), vec!["build", "main.pdf", "main.tex"]);
    assert!(dir.join("build/main.synctex.gz").is_file());
    assert!(dir.join("build/main.log").is_file());

    // Second build with no changes still succeeds and keeps main.pdf.
    let out2 = ourtex()
        .args(["compile", tex.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out2.status.success(), "{}", text(&out2));
    assert!(dir.join("main.pdf").is_file());
}

#[test]
fn output_dir_receives_only_the_pdf_and_cleans_temp() {
    if !have("pdflatex") {
        return;
    }
    let dir = scratch("outdir");
    let tex = write_named_doc(&dir, "ourtex_o_ok.tex", "Hi");
    let out_dir = dir.join("out");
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
    assert_eq!(dir_entries(&out_dir), vec!["ourtex_o_ok.pdf"]);
    assert!(dir.join("build/ourtex_o_ok.synctex.gz").is_file());
    assert!(find_temp_dirs_for_stem("ourtex_o_ok").is_empty());
}

#[test]
fn output_dir_failing_build_saves_log_and_cleans_temp() {
    if !have("pdflatex") {
        return;
    }
    let dir = scratch("outdir-fail");
    let tex = write_named_doc(&dir, "ourtex_o_fail.tex", "Hello \\undefinedcommand world");
    let out_dir = dir.join("out");
    let out = ourtex()
        .args([
            "compile",
            tex.to_str().unwrap(),
            "-o",
            out_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let t = text(&out);
    assert!(t.contains("ourtex_o_fail.tex:3:"), "no file:line in: {t}");
    assert!(!out_dir.join("ourtex_o_fail.pdf").exists());
    assert!(dir.join("build/ourtex_o_fail.log").is_file());
    assert!(find_temp_dirs_for_stem("ourtex_o_fail").is_empty());
}

#[test]
fn bibtex_builds_in_both_modes_without_undefined_citations() {
    if !have("pdflatex") || !have("latexmk") || !have("bibtex") {
        return;
    }
    for mode in ["default", "outdir"] {
        let dir = scratch(&format!("bibtex-{mode}"));
        let bib = dir.join("refs.bib");
        fs::write(
            &bib,
            "@article{key1,\n  author={Doe, Jane},\n  title={Test Title},\n  year={2025}\n}\n",
        )
        .unwrap();
        let tex = write_doc(
            &dir,
            "See \\cite{key1}.\n\\bibliographystyle{plain}\n\\bibliography{refs}",
        );

        let mut cmd = ourtex();
        cmd.args(["compile", tex.to_str().unwrap()]);
        let out_dir = dir.join("out");
        if mode == "outdir" {
            cmd.args(["-o", out_dir.to_str().unwrap()]);
        }
        let out = cmd.output().unwrap();
        let t = text(&out);
        assert!(out.status.success(), "{mode} failed: {t}");
        let expected_pdf = if mode == "outdir" {
            out_dir.join("main.pdf")
        } else {
            dir.join("main.pdf")
        };
        assert!(expected_pdf.is_file(), "{mode}: missing PDF");
        if mode == "default" {
            let log = fs::read_to_string(dir.join("build/main.log")).unwrap_or_default();
            assert!(
                !log.contains("Citation `key1' on page"),
                "{mode}: undefined citation in log:\n{log}"
            );
        }
    }
}

#[test]
fn clean_removes_build_files_and_all_removes_pdf() {
    if !have("pdflatex") {
        return;
    }
    let dir = scratch("clean");
    let bib = dir.join("refs.bib");
    fs::write(&bib, "").unwrap();
    let tex = write_doc(&dir, "Hello clean.");

    let out = ourtex()
        .args(["compile", tex.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    assert!(dir.join("build").is_dir());
    assert!(dir.join("main.pdf").is_file());

    let clean = ourtex()
        .args(["clean", tex.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(clean.status.success(), "{}", text(&clean));
    assert!(!dir.join("build").exists());
    assert!(dir.join("main.pdf").is_file());
    assert!(tex.is_file());
    assert!(bib.is_file());

    let clean_all = ourtex()
        .args(["clean", tex.to_str().unwrap(), "--all"])
        .output()
        .unwrap();
    assert!(clean_all.status.success(), "{}", text(&clean_all));
    assert!(!dir.join("main.pdf").exists());
    assert!(tex.is_file());
    assert!(bib.is_file());
}

#[test]
fn clean_missing_input_exits_with_usage_error() {
    let out = ourtex()
        .args(["clean", "no-such-file.tex"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn no_latexmk_fallback_produces_pdf_beside_source() {
    let Some(pdflatex) = locate_tool("pdflatex") else {
        return;
    };
    let dir = scratch("no-latexmk");
    let bin_dir = dir.join("only-engine");
    fs::create_dir_all(&bin_dir).unwrap();
    let link = if cfg!(windows) {
        bin_dir.join("pdflatex.exe")
    } else {
        bin_dir.join("pdflatex")
    };
    #[cfg(unix)]
    std::os::unix::fs::symlink(&pdflatex, &link).unwrap();
    #[cfg(windows)]
    fs::copy(&pdflatex, &link).unwrap();

    let tex = write_doc(&dir, "Hello fallback.");
    let out = ourtex()
        .env("PATH", &bin_dir)
        .args(["compile", tex.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("latexmk not found"));
    assert!(dir.join("main.pdf").is_file());
    assert!(dir.join("build/main.log").is_file());
}
