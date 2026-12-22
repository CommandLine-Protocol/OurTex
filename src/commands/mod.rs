//! CLI subcommands.

pub mod clean;
pub mod doctor;
pub mod engines;
pub mod notice;
pub mod open;
pub mod update;
pub mod watch;

use std::path::PathBuf;

use clap::Args;

use crate::compiler::{self, Options, Outcome};
use crate::engines::Engine;
use crate::error::Result;
use crate::ui;

/// Arguments shared by `compile`, `build` and `watch`.
#[derive(Args, Debug, Clone)]
pub struct CommonArgs {
    /// Path to the main .tex file
    pub file: PathBuf,

    /// LaTeX engine (default: `% !TEX program` comment, $OURTEX_ENGINE, then pdflatex)
    #[arg(short, long, value_enum)]
    pub engine: Option<Engine>,

    /// Writes only the PDF there; build files use a temporary folder that is deleted afterwards, so these builds always start from scratch
    #[arg(short = 'o', long, value_name = "DIR")]
    pub output_dir: Option<PathBuf>,

    /// Show the full output of latexmk / the engine
    #[arg(short, long)]
    pub verbose: bool,
}

impl CommonArgs {
    pub fn options(&self) -> Options {
        Options {
            engine: self.engine,
            output_dir: self.output_dir.clone(),
            verbose: self.verbose,
        }
    }
}

#[derive(Args, Debug, Clone)]
pub struct BuildArgs {
    #[command(flatten)]
    pub common: CommonArgs,

    /// Open the PDF in the default viewer after a successful build
    #[arg(long)]
    pub open: bool,
}

#[derive(Args, Debug, Clone)]
pub struct WatchArgs {
    #[command(flatten)]
    pub common: CommonArgs,

    /// Open the PDF after the first successful build
    #[arg(long)]
    pub open: bool,
}

/// Compile and print the success line. Failures are printed by the compiler.
pub fn compile_and_report(args: &CommonArgs) -> Result<Outcome> {
    let outcome = compiler::compile(&args.file, &args.options())?;
    let warnings = match outcome.warnings {
        0 => String::new(),
        1 => ", 1 warning".to_string(),
        n => format!(", {n} warnings"),
    };
    ui::success(format!(
        "Built {} ({}, {:.1}s{warnings})",
        outcome.pdf.display(),
        outcome.engine,
        outcome.elapsed.as_secs_f32()
    ));
    Ok(outcome)
}

pub fn compile(args: CommonArgs) -> Result<()> {
    compile_and_report(&args).map(|_| ())
}

pub fn build(args: BuildArgs) -> Result<()> {
    let outcome = compile_and_report(&args.common)?;
    if args.open {
        open::open_pdf(&outcome.pdf)?;
    }
    Ok(())
}
