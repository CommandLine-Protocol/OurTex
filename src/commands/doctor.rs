use super::update;
use crate::engines::{Engine, SUPPORT_TOOLS};
use crate::error::{Error, Result};
use crate::{ui, util};

fn row(status: String, name: &str, detail: &str) {
    ui::info(format!("  {status} {name:<10} {detail}"));
}

pub fn run() -> Result<()> {
    ui::info(format!(
        "OurTeX {} ({} {})\n",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    ));

    ui::info("LaTeX engines (at least one required)");
    let mut engines_found = 0;
    for engine in Engine::ALL {
        match engine.locate() {
            Some(path) => {
                engines_found += 1;
                let version = util::tool_version(&path, "--version").unwrap_or_default();
                row(ui::status_ok("ok     "), engine.binary(), &version);
                ui::info(format!(
                    "                        {}",
                    ui::dim(&path.display().to_string())
                ));
            }
            None => row(ui::status_bad("missing"), engine.binary(), ""),
        }
    }

    ui::info("\nSupporting tools");
    let mut latexmk_found = false;
    for tool in SUPPORT_TOOLS.iter() {
        match util::find_in_path(tool.name) {
            Some(path) => {
                if tool.name == "latexmk" {
                    latexmk_found = true;
                }
                let version = if tool.name == "makeindex" {
                    String::new() // makeindex has no reliable --version output
                } else {
                    util::tool_version(&path, "--version").unwrap_or_default()
                };
                row(ui::status_ok("ok     "), tool.name, &version);
            }
            None => row(ui::status_warn("missing"), tool.name, tool.purpose),
        }
    }
    for name in update::TOOLS {
        match update::locate(name) {
            Some(path) => {
                let mut version = util::tool_version(&path, "--version").unwrap_or_default();
                if name == "curl" {
                    // It goes on to list every library it links to.
                    version.truncate(version.find(" (").unwrap_or(version.len()));
                }
                row(ui::status_ok("ok     "), name, &version);
            }
            None => row(
                ui::status_warn("missing"),
                name,
                "needed by `ourtex update` and the update notice",
            ),
        }
    }

    if latexmk_found && cfg!(not(windows)) && util::find_in_path("perl").is_none() {
        ui::warn("latexmk is a Perl script and `perl` was not found; install Perl.");
    }
    if cfg!(target_os = "linux") && util::find_in_path("xdg-open").is_none() {
        ui::warn("`xdg-open` not found; `ourtex open` may not be able to launch a PDF viewer (install xdg-utils).");
    }

    ui::info("");
    if engines_found == 0 {
        return Err(
            Error::missing("no LaTeX engine found on your PATH").with_hint(util::install_hint())
        );
    }
    if !latexmk_found {
        ui::warn("latexmk is missing: OurTeX will run the engine directly, without automatic bibliography or index passes. Installing latexmk is recommended.");
    }
    ui::success("Ready. Try: ourtex build main.tex --open");
    Ok(())
}
