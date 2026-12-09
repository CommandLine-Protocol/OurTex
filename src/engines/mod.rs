//! LaTeX engines OurTeX can drive, plus the supporting tools it looks for.

use clap::ValueEnum;
use std::fmt;
use std::path::PathBuf;

use crate::{ui, util};

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Engine {
    Pdflatex,
    Xelatex,
    Lualatex,
}

impl Engine {
    pub const ALL: [Engine; 3] = [Engine::Pdflatex, Engine::Xelatex, Engine::Lualatex];

    /// Executable name.
    pub fn binary(self) -> &'static str {
        match self {
            Engine::Pdflatex => "pdflatex",
            Engine::Xelatex => "xelatex",
            Engine::Lualatex => "lualatex",
        }
    }

    /// The latexmk option that selects this engine.
    pub fn latexmk_flag(self) -> &'static str {
        match self {
            Engine::Pdflatex => "-pdf",
            Engine::Xelatex => "-xelatex",
            Engine::Lualatex => "-lualatex",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Engine::Pdflatex => "Fast, most compatible; limited Unicode and system fonts",
            Engine::Xelatex => "Unicode and system fonts (fontspec)",
            Engine::Lualatex => "Unicode, system fonts and Lua scripting",
        }
    }

    /// Lenient parser for magic comments and environment variables.
    pub fn parse(s: &str) -> Option<Engine> {
        match s.trim().to_lowercase().as_str() {
            "pdflatex" | "pdftex" | "pdf" => Some(Engine::Pdflatex),
            "xelatex" | "xetex" => Some(Engine::Xelatex),
            "lualatex" | "luatex" => Some(Engine::Lualatex),
            _ => None,
        }
    }

    pub fn locate(self) -> Option<PathBuf> {
        util::find_in_path(self.binary())
    }
}

impl fmt::Display for Engine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.binary())
    }
}

/// Engine used when nothing else is specified.
pub const DEFAULT: Engine = Engine::Pdflatex;

/// Environment variable that overrides the default engine.
pub const ENV_VAR: &str = "OURTEX_ENGINE";

/// Pick an engine. Precedence: `--engine` flag, `% !TEX program = ...` magic
/// comment, `OURTEX_ENGINE`, then pdfLaTeX. Returns the engine and why.
pub fn select(cli: Option<Engine>, source: &str) -> (Engine, &'static str) {
    if let Some(e) = cli {
        return (e, "--engine");
    }
    if let Some(e) = magic_engine(source) {
        return (e, "magic comment");
    }
    if let Ok(v) = std::env::var(ENV_VAR) {
        match Engine::parse(&v) {
            Some(e) => return (e, ENV_VAR),
            None => ui::warn(format!(
                "ignoring {ENV_VAR}={v:?}: expected pdflatex, xelatex or lualatex"
            )),
        }
    }
    (DEFAULT, "default")
}

/// Parse `% !TEX program = xelatex` (also `TS-program`) from the first lines.
pub fn magic_engine(source: &str) -> Option<Engine> {
    for line in source.lines().take(20) {
        let line = line.trim_start();
        if !line.starts_with('%') {
            continue;
        }
        let lower = line.trim_start_matches('%').trim().to_lowercase();
        let Some(rest) = lower.strip_prefix("!tex") else {
            continue;
        };
        let rest = rest.trim_start();
        let Some(rest) = rest
            .strip_prefix("ts-program")
            .or_else(|| rest.strip_prefix("program"))
        else {
            continue;
        };
        let Some(value) = rest.trim_start().strip_prefix('=') else {
            continue;
        };
        if let Some(engine) = Engine::parse(value) {
            return Some(engine);
        }
    }
    None
}

/// Supporting tools reported by `ourtex doctor`.
pub struct Tool {
    pub name: &'static str,
    pub purpose: &'static str,
}

pub const SUPPORT_TOOLS: [Tool; 5] = [
    Tool {
        name: "latexmk",
        purpose: "build automation (reruns, bibliographies, indexes)",
    },
    Tool {
        name: "bibtex",
        purpose: "classic bibliographies",
    },
    Tool {
        name: "biber",
        purpose: "biblatex bibliographies",
    },
    Tool {
        name: "makeindex",
        purpose: "indexes and glossaries",
    },
    Tool {
        name: "synctex",
        purpose: "editor <-> PDF synchronisation",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_engine_names() {
        assert_eq!(Engine::parse("XeLaTeX"), Some(Engine::Xelatex));
        assert_eq!(Engine::parse(" luatex "), Some(Engine::Lualatex));
        assert_eq!(Engine::parse("pdflatex"), Some(Engine::Pdflatex));
        assert_eq!(Engine::parse("word"), None);
    }

    #[test]
    fn reads_magic_comment() {
        let src = "% !TEX program = xelatex\n\\documentclass{article}\n";
        assert_eq!(magic_engine(src), Some(Engine::Xelatex));
        let src = "%!TEX TS-program = LuaLaTeX\n\\documentclass{article}\n";
        assert_eq!(magic_engine(src), Some(Engine::Lualatex));
        assert_eq!(magic_engine("\\documentclass{article}"), None);
        assert_eq!(magic_engine("% just a comment\n"), None);
    }

    #[test]
    fn flag_beats_magic_comment() {
        let src = "% !TEX program = xelatex\n";
        let (e, why) = select(Some(Engine::Lualatex), src);
        assert_eq!(e, Engine::Lualatex);
        assert_eq!(why, "--engine");
    }
}
