//! Runs latexmk (or the bare engine as a fallback) and reports the result.

pub mod log;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::engines::{self, Engine};
use crate::error::{Error, Result};
use crate::{ui, util};

#[derive(Debug, Clone, Default)]
pub struct Options {
    pub engine: Option<Engine>,
    pub output_dir: Option<PathBuf>,
    pub verbose: bool,
}

#[derive(Debug)]
pub struct Outcome {
    pub pdf: PathBuf,
    pub engine: Engine,
    pub warnings: usize,
    pub elapsed: Duration,
}

/// Accept `main.tex` or `main` and make sure it is a file.
pub fn resolve_input(p: &Path) -> Result<PathBuf> {
    if p.is_file() {
        return Ok(p.to_path_buf());
    }
    if p.extension().is_none() {
        let with_ext = p.with_extension("tex");
        if with_ext.is_file() {
            return Ok(with_ext);
        }
    }
    if p.is_dir() {
        return Err(Error::usage(format!(
            "`{}` is a directory; expected a .tex file",
            p.display()
        )));
    }
    Err(Error::usage(format!("cannot find `{}`", p.display()))
        .with_hint("Check the path, for example: ourtex compile main.tex"))
}

/// Where the PDF for `input` will be written.
pub fn pdf_path(input: &Path, output_dir: Option<&Path>) -> PathBuf {
    let stem = input.file_stem().unwrap_or_default();
    let mut name = stem.to_os_string();
    name.push(".pdf");
    match output_dir {
        Some(dir) => dir.join(name),
        None => input.parent().unwrap_or_else(|| Path::new("")).join(name),
    }
}

fn run(mut cmd: Command, verbose: bool) -> std::io::Result<(bool, String)> {
    cmd.stdin(Stdio::null());
    if verbose {
        let status = cmd.status()?;
        Ok((status.success(), String::new()))
    } else {
        let out = cmd.output()?;
        let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
        text.push_str(&String::from_utf8_lossy(&out.stderr));
        Ok((out.status.success(), text))
    }
}

fn spawn_error(tool: &str, e: std::io::Error) -> Error {
    if e.kind() == std::io::ErrorKind::NotFound {
        Error::missing(format!("could not start `{tool}`: not found"))
            .with_hint(util::install_hint())
    } else {
        Error::failed(format!("could not start `{tool}`: {e}"))
    }
}

pub fn compile(input: &Path, opts: &Options) -> Result<Outcome> {
    let input = resolve_input(input)?;
    let source = String::from_utf8_lossy(&fs::read(&input)?).into_owned();
    let (engine, reason) = engines::select(opts.engine, &source);

    let engine_path = engine.locate().ok_or_else(|| {
        let others: Vec<String> = Engine::ALL
            .iter()
            .filter(|e| **e != engine && e.locate().is_some())
            .map(|e| e.to_string())
            .collect();
        let hint = if others.is_empty() {
            util::install_hint()
        } else {
            format!(
                "Available engines: {}. Pick one with --engine, or run `ourtex doctor`.",
                others.join(", ")
            )
        };
        Error::missing(format!(
            "`{}` was not found on your PATH (engine chosen via {reason}).",
            engine.binary()
        ))
        .with_hint(hint)
    })?;

    let dir = util::parent_or_dot(&input);
    let file_name = input
        .file_name()
        .ok_or_else(|| Error::usage("invalid input path"))?
        .to_os_string();
    let outdir_abs = opts.output_dir.as_deref().map(util::absolute);
    if let Some(d) = &outdir_abs {
        fs::create_dir_all(d)?;
    }
    let stem = input
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let log_path = outdir_abs
        .clone()
        .unwrap_or_else(|| dir.clone())
        .join(format!("{stem}.log"));
    let pdf = pdf_path(&input, opts.output_dir.as_deref());

    let latexmk = util::find_in_path("latexmk");
    let tool_desc = if latexmk.is_some() {
        "latexmk"
    } else {
        "engine only"
    };
    ui::step(format!(
        "Compiling {} with {} ({tool_desc})",
        input.display(),
        engine
    ));
    if latexmk.is_none() {
        ui::warn("latexmk not found; running the engine directly (no automatic bibliography/index passes).");
    }

    let started = Instant::now();
    let mut ok;
    let mut captured = String::new();

    if let Some(latexmk) = latexmk {
        let mut cmd = Command::new(latexmk);
        cmd.current_dir(&dir)
            .arg(engine.latexmk_flag())
            .arg("-interaction=nonstopmode")
            .arg("-file-line-error")
            .arg("-synctex=1");
        if let Some(d) = &outdir_abs {
            cmd.arg(format!("-outdir={}", d.display()));
        }
        cmd.arg(&file_name);
        let (success, text) = run(cmd, opts.verbose).map_err(|e| spawn_error("latexmk", e))?;
        ok = success;
        captured = text;
    } else {
        ok = true;
        for _pass in 0..2 {
            let mut cmd = Command::new(&engine_path);
            cmd.current_dir(&dir)
                .arg("-interaction=nonstopmode")
                .arg("-file-line-error")
                .arg("-synctex=1");
            if let Some(d) = &outdir_abs {
                cmd.arg(format!("-output-directory={}", d.display()));
            }
            cmd.arg(&file_name);
            let (success, text) =
                run(cmd, opts.verbose).map_err(|e| spawn_error(engine.binary(), e))?;
            captured = text;
            if !success {
                ok = false;
                break;
            }
        }
    }

    let log_text = fs::read(&log_path)
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();

    if !ok || !pdf.is_file() {
        let diags = log::parse_log(&log_text);
        report_failure(&diags, &input, &captured, &log_text, opts.verbose);
        let count = diags.len();
        let msg = if count > 0 {
            format!(
                "compilation failed ({count} error{})",
                if count == 1 { "" } else { "s" }
            )
        } else {
            "compilation failed".to_string()
        };
        let mut err = Error::failed(msg);
        err = err.with_hint(format!("Full log: {}", log_path.display()));
        return Err(err);
    }

    Ok(Outcome {
        pdf,
        engine,
        warnings: log::count_warnings(&log_text),
        elapsed: started.elapsed(),
    })
}

fn report_failure(
    diags: &[log::Diagnostic],
    input: &Path,
    captured: &str,
    log_text: &str,
    verbose: bool,
) {
    let base = input.parent().filter(|p| !p.as_os_str().is_empty());
    let default_file = input.display().to_string();

    for d in diags {
        let file = match (&d.file, base) {
            (Some(f), Some(b)) => b.join(f).display().to_string(),
            (Some(f), None) => f.clone(),
            (None, _) => default_file.clone(),
        };
        match d.line {
            Some(l) => ui::raw_err(format!("{file}:{l}: {}", d.message)),
            None => ui::raw_err(format!("{file}: {}", d.message)),
        }
        for c in &d.context {
            ui::raw_err(format!("    {c}"));
        }
        if let Some(h) = &d.hint {
            ui::raw_err(format!("    hint: {h}"));
        }
    }

    if diags.is_empty() && !verbose {
        // No parsable TeX error: show the tail of whatever the tools printed.
        let text = if captured.trim().is_empty() {
            log_text
        } else {
            captured
        };
        let lines: Vec<&str> = text.lines().collect();
        let start = lines.len().saturating_sub(25);
        for l in &lines[start..] {
            ui::raw_err(l);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pdf_path_next_to_source() {
        assert_eq!(
            pdf_path(Path::new("main.tex"), None),
            PathBuf::from("main.pdf")
        );
        assert_eq!(
            pdf_path(Path::new("docs/paper.tex"), None),
            PathBuf::from("docs/paper.pdf")
        );
        assert_eq!(
            pdf_path(Path::new("main.tex"), Some(Path::new("build"))),
            PathBuf::from("build/main.pdf")
        );
    }

    #[test]
    fn resolve_input_rejects_missing() {
        let e = resolve_input(Path::new("definitely-not-here.tex")).unwrap_err();
        assert_eq!(e.code, crate::error::EXIT_SETUP);
    }
}
