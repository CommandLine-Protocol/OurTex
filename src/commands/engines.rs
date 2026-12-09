use crate::engines::{self, Engine};
use crate::error::Result;
use crate::ui;

pub fn run() -> Result<()> {
    let default = std::env::var(engines::ENV_VAR)
        .ok()
        .and_then(|v| Engine::parse(&v))
        .unwrap_or(engines::DEFAULT);

    ui::info("Available compilation engines:\n");
    for engine in Engine::ALL {
        let path = engine.locate();
        let status = if path.is_some() {
            ui::status_ok("available")
        } else {
            ui::status_bad("missing  ")
        };
        let marker = if engine == default { " (default)" } else { "" };
        ui::info(format!(
            "  {:<9} {}  {}{marker}",
            engine.binary(),
            status,
            engine.description()
        ));
        if let Some(p) = path {
            ui::info(format!("            {}", ui::dim(&p.display().to_string())));
        }
    }
    ui::info(format!(
        "\nSelect one with --engine <name>, a `% !TEX program = xelatex` comment at the top of your file,\nor the {} environment variable.",
        engines::ENV_VAR
    ));
    if Engine::ALL.iter().all(|e| e.locate().is_none()) {
        ui::warn("no engines found. Run `ourtex doctor` for installation help.");
    }
    Ok(())
}
