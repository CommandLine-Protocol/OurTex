use std::fs;
use std::path::Path;

use crate::error::Result;
use crate::{compiler, ui, util};

/// Allow-listed build artifact extensions removed by `ourtex clean`.
pub const CLEAN_EXTENSIONS: &[&str] = &[
    "aux",
    "log",
    "fls",
    "fdb_latexmk",
    "toc",
    "out",
    "lof",
    "lot",
    "bbl",
    "blg",
    "bcf",
    "run.xml",
    "idx",
    "ind",
    "ilg",
    "glo",
    "gls",
    "glg",
    "nav",
    "snm",
    "vrb",
    "xdv",
    "dvi",
    "synctex.gz",
    "pdf",
];

/// Return true if `file_name` is `<stem>.<ext>` for an allow-listed build extension.
pub fn is_cleanable(file_name: &str, stem: &str) -> bool {
    let Some(rest) = file_name
        .strip_prefix(stem)
        .and_then(|s| s.strip_prefix('.'))
    else {
        return false;
    };
    CLEAN_EXTENSIONS.contains(&rest)
}

pub fn run(file: &Path, all: bool) -> Result<()> {
    let input = compiler::resolve_input(file)?;
    let source_dir = util::parent_or_dot(&input);
    let build_dir = source_dir.join("build");
    let stem = input
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();

    let mut removed = Vec::new();

    if build_dir.is_dir() {
        for entry in fs::read_dir(&build_dir)? {
            let entry = entry?;
            let path = entry.path();
            if !entry.file_type()?.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if is_cleanable(&name, &stem) {
                fs::remove_file(&path)?;
                ui::info(format!("Removed {}", path.display()));
                removed.push(path);
            }
        }

        let is_empty = fs::read_dir(&build_dir)?.next().is_none();
        if is_empty {
            fs::remove_dir(&build_dir)?;
            ui::info(format!("Removed {}", build_dir.display()));
            removed.push(build_dir);
        }
    }

    if all {
        let pdf = compiler::pdf_path(&input, None);
        if pdf.is_file() {
            fs::remove_file(&pdf)?;
            ui::info(format!("Removed {}", pdf.display()));
            removed.push(pdf);
        }
    }

    if removed.is_empty() {
        ui::info("Nothing to clean.");
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_matcher_accepts_allow_list_only() {
        for ext in CLEAN_EXTENSIONS {
            let name = format!("main.{ext}");
            assert!(is_cleanable(&name, "main"), "expected {name} to match");
        }

        for keep in [
            "main.tex",
            "main.bib",
            "main.sty",
            "main.cls",
            "main.png",
            "main.jpg",
            "main.svg",
            "main.txt",
            "other.aux",
            "main2.aux",
            "main.aux.bak",
            "main",
            "main.",
            "main.synctex",
            "main.xml",
        ] {
            assert!(!is_cleanable(keep, "main"), "expected {keep} NOT to match");
        }
    }
}
