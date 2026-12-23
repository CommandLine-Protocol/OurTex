//! OurTeX: write LaTeX, compile locally, open your PDF.
//!
//! OurTeX is not a TeX engine. It drives the TeX Live tools you already have
//! (latexmk, pdfLaTeX, XeLaTeX, LuaLaTeX) behind one simple, editor-independent CLI.

mod commands;
mod compiler;
mod engines;
mod error;
mod ui;
mod util;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "ourtex",
    version,
    about = "Write LaTeX. Compile locally. Open your PDF.",
    long_about = "OurTeX compiles LaTeX documents locally using your installed TeX distribution.\n\
                  Free, open source, no accounts, no cloud, no limits.",
    arg_required_else_help = true
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Compile a LaTeX document to PDF
    Compile(commands::CommonArgs),
    /// Compile a document, optionally opening the PDF (`--open`)
    Build(commands::BuildArgs),
    /// Watch for file changes and recompile
    Watch(commands::WatchArgs),
    /// Remove build files (add `--all` to also remove the PDF)
    Clean {
        /// Path to the main .tex file
        file: PathBuf,

        /// Also remove the PDF beside the source file
        #[arg(long)]
        all: bool,
    },
    /// Check the installation and dependencies
    Doctor,
    /// Show available compilation engines
    Engines,
    /// Open an existing PDF in the default viewer
    Open {
        /// The PDF to open (a .tex path opens its PDF)
        file: PathBuf,
    },
    /// Update ourtex itself (asks before replacing anything)
    Update {
        /// Only report whether a newer release exists
        #[arg(long, conflicts_with = "tag")]
        check: bool,

        /// Install a specific release, older ones included
        #[arg(long = "version", value_name = "vX.Y.Z")]
        tag: Option<String>,

        /// Do not ask for confirmation
        #[arg(short, long)]
        yes: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    // `watch` never returns, so it shows its own notice at startup.
    let notice = match cli.command {
        Command::Compile(_) | Command::Build(_) | Command::Doctor => commands::notice::start(),
        _ => None,
    };
    let result = match cli.command {
        Command::Compile(a) => commands::compile(a),
        Command::Build(a) => commands::build(a),
        Command::Watch(a) => commands::watch::run(a),
        Command::Clean { file, all } => commands::clean::run(&file, all),
        Command::Doctor => commands::doctor::run(),
        Command::Engines => commands::engines::run(),
        Command::Open { file } => commands::open::run(&file),
        Command::Update { check, tag, yes } => commands::update::run(check, tag.as_deref(), yes),
    };

    let code = match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            if !e.message.is_empty() {
                ui::error(&e.message);
            }
            if let Some(h) = &e.hint {
                ui::hint(h);
            }
            ExitCode::from(e.code.clamp(1, 255) as u8)
        }
    };
    if let Some(notice) = notice {
        notice.finish();
    }
    code
}
