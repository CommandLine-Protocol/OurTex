use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::{ui, util};

/// `ourtex open main.pdf` (a `.tex` path is mapped to its PDF).
pub fn run(file: &Path) -> Result<()> {
    let mut path: PathBuf = file.to_path_buf();
    if path
        .extension()
        .map(|e| e.eq_ignore_ascii_case("tex"))
        .unwrap_or(false)
    {
        path.set_extension("pdf");
    }
    if !path.exists() && path.extension().is_none() {
        path.set_extension("pdf");
    }
    if !path.is_file() {
        return Err(Error::usage(format!("cannot find `{}`", path.display()))
            .with_hint("Build it first: ourtex compile main.tex"));
    }
    open_pdf(&path)
}

/// Open a PDF with the operating system's default viewer.
pub fn open_pdf(pdf: &Path) -> Result<()> {
    let abs = util::absolute(pdf);
    ui::step(format!("Opening {}", pdf.display()));
    open::that_detached(abs).map_err(|e| {
        Error::failed(format!("could not open {}: {e}", pdf.display()))
            .with_hint("Make sure a default PDF viewer is installed, or open the file manually.")
    })
}
