// SPDX-License-Identifier: GPL-3.0-or-later

//! The cook program: cooks the Bundles of a project.

use std::{io, num::NonZeroUsize, path::PathBuf, process::ExitCode, sync::Arc};

use assets_pipeline::{
    cook::{AssetCooker, CookMode, CookSelection},
    processor::ProcessorRegistry,
};
use clap::{ArgGroup, Parser};
use thiserror::Error;
use vfs::VfsPath;

mod project;
mod report;

use project::Project;
use report::Printer;

/// Cooks the Bundles of a project, or every Bundle of it.
///
/// A Bundle Name is the path of its Bundle Config below the config root of the
/// project, without the extension, so the name `level1/hero` names the config
/// `bundles/level1/hero.toml`. The program resolves every name that it is given
/// before it starts, so a name that no config answers cooks nothing.
///
/// The program prints the progress of the cook on the standard error and keeps
/// the standard output for the data of a command, which a cook has none of. A
/// cook that writes every Bundle exits 0, a cook that fails a Bundle exits 1, and
/// a usage or tool failure exits 2.
#[derive(Debug, Parser)]
#[command(
    name = "cook",
    version,
    about = "Cook the Bundles of a project",
    group = ArgGroup::new("target").required(true).args(["names", "all"])
)]
struct Cli {
    /// Bundles to cook, each the path of its Bundle Config below the config root
    /// of the project, without the extension.
    #[arg(value_name = "NAME", num_args = 0..)]
    names: Vec<String>,

    /// Cook every Bundle of the project.
    #[arg(long)]
    all: bool,

    /// Write a Debug Bundle in place of the Bundle file.
    #[arg(long)]
    debug: bool,

    /// Workers of the Thread Pool of the cook.
    #[arg(long, value_name = "N")]
    workers: Option<NonZeroUsize>,

    /// The project root, which holds the Bundle Configs and the content.
    #[arg(long, value_name = "DIR", default_value = ".")]
    project: PathBuf,
}

/// A reason the program did not cook the project that it was given.
#[derive(Debug, Error)]
pub enum ToolError {
    /// The project root does not open as a directory.
    #[error("the project {root} does not open: {source}")]
    Project {
        /// The project root that the command line names.
        root: PathBuf,
        /// The reason the root does not open.
        #[source]
        source: io::Error,
    },
    /// The virtual file system does not hold its own directories.
    #[error("the virtual file system does not hold: {0}")]
    Home(#[source] io::Error),
    /// A virtual path does not hold.
    #[error(transparent)]
    Path(#[from] vfs::PathError),
    /// A Bundle Name does not read as a virtual path.
    #[error(
        "the Bundle Name {name} does not read as a virtual path, which holds only the bytes a-z, 0-9, '.', '_' and '-': {source}"
    )]
    Invalid {
        /// The Bundle Name that the command line names.
        name: String,
        /// The reason the name does not read as a virtual path.
        #[source]
        source: vfs::PathError,
    },
    /// A Bundle Name answers no Bundle Config.
    #[error("no Bundle Config answers the name {name}, which reads as {config}")]
    Unknown {
        /// The Bundle Name that the command line names.
        name: String,
        /// The config path that the name reads as.
        config: VfsPath,
    },
    /// A Bundle Config does not read.
    #[error("the Bundle Config {path} does not read: {source}")]
    Read {
        /// The config path.
        path: VfsPath,
        /// The reason the file does not read.
        #[source]
        source: io::Error,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cook(&cli) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("cook: {error}");
            ExitCode::from(2)
        }
    }
}

/// Cooks the Bundles that `cli` selects, and gives the exit code of the run.
///
/// # Errors
///
/// Returns a [ToolError] when the project does not open, when a Bundle Name
/// answers no Bundle Config, or when a Bundle Config does not read.
fn cook(cli: &Cli) -> Result<ExitCode, ToolError> {
    let project = Project::open(&cli.project)?;
    let selection = if cli.all {
        CookSelection::All
    } else {
        CookSelection::named(project.configs(&cli.names)?)
    };
    let registry = Arc::new(ProcessorRegistry::new());
    let cooker = match cli.workers {
        Some(workers) => AssetCooker::with_workers(
            Arc::clone(project.vfs()),
            project.config_root().clone(),
            project.output_root().clone(),
            registry,
            workers,
        ),
        None => AssetCooker::new(
            Arc::clone(project.vfs()),
            project.config_root().clone(),
            project.output_root().clone(),
            registry,
        ),
    };
    let mode = if cli.debug {
        CookMode::Debug
    } else {
        CookMode::Release
    };
    let cooker = cooker
        .with_mode(mode)
        .with_selection(selection)
        .with_report(Arc::new(Printer));

    match cooker.cook() {
        Ok(()) => Ok(ExitCode::SUCCESS),
        Err(failures) => {
            for failure in failures.iter() {
                eprintln!("cook: {failure}");
            }
            Ok(ExitCode::from(1))
        }
    }
}
