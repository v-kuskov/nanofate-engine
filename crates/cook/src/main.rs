// SPDX-License-Identifier: GPL-3.0-or-later

//! The cook program: cooks the Bundles of a project and prints what they hold.

use std::{io, num::NonZeroUsize, path::PathBuf, process::ExitCode, sync::Arc, time::Duration};

use assets::{AssetId, AssetName, BundleError};
use assets_pipeline::{
    cook::{AssetCooker, AssetPathError, CookError, CookMode, CookReport, CookSelection},
    processor::ProcessorRegistry,
};
use clap::{ArgGroup, Args, Parser, Subcommand};
use thiserror::Error;
use vfs::VfsPath;

mod inspect;
mod json;
mod project;
mod report;
mod table;
mod validate;
mod view;
mod watch;

use inspect::{Request, View};
use project::{Artifact, Forms, Project};
use report::Printer;

/// Cooks the Bundles of a project, and prints what a Bundle holds.
///
/// A Bundle Name is the path of its Bundle Config below the config root of the
/// project, without the extension, so the name `level1/hero` names the config
/// `bundles/level1/hero.toml`. The program resolves every name that it is given
/// before it starts, so a name that no config answers cooks nothing.
///
/// The program prints the progress of a cook on the standard error and keeps
/// the standard output for the data of a command, which a cook has none of. A
/// cook that writes every Bundle exits 0, a cook that fails a Bundle exits 1, and
/// a usage or tool failure exits 2.
#[derive(Debug, Parser)]
#[command(
    name = "cook",
    version,
    about = "Cook the Bundles of a project and print what they hold",
    group = ArgGroup::new("target").required(true).args(["names", "all"]),
    subcommand_negates_reqs = true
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
    #[arg(long, global = true, value_name = "DIR", default_value = ".")]
    project: PathBuf,

    /// Write the machine-readable form on the standard output, which holds no
    /// progress line and no color.
    #[arg(long, global = true)]
    json: bool,

    /// The command to run, or none to cook the Bundles of the project.
    #[command(subcommand)]
    command: Option<Command>,
}

/// What the program does with the project that it is given.
#[derive(Debug, Subcommand)]
enum Command {
    /// Print the Member Tree of a Bundle, the flat table of its Members, or one
    /// Member of it.
    Inspect(Inspect),

    /// Report the Bundle Defects of the Bundles of the project.
    Validate(Validate),

    /// Cook the whole project in Debug Cook Mode after every change of the
    /// content or of the Bundle Configs, and write no Bundle file.
    Watch(Watch),
}

/// Watches the project and cooks it after every change.
#[derive(Debug, Args)]
struct Watch {
    /// How long the project must lie quiet before a cook starts.
    #[arg(long, value_name = "MS", default_value_t = 250)]
    debounce_ms: u64,
}

impl Watch {
    /// Returns how long the project must lie quiet before a cook starts.
    fn debounce(&self) -> Duration {
        Duration::from_millis(self.debounce_ms)
    }
}

/// Prints what a Bundle holds.
#[derive(Debug, Args)]
struct Inspect {
    /// The Bundle to inspect, the path of its Bundle Config below the config root
    /// of the project, without the extension.
    #[arg(value_name = "NAME", required_unless_present = "asset")]
    name: Option<String>,

    /// The Member to report, by name or by Asset Id. A name without a Bundle
    /// Name reads every Bundle of the Output Tree.
    #[arg(long, value_name = "NAME|ID", conflicts_with_all = ["flat", "both"])]
    asset: Option<String>,

    /// Read the Bundle file, and fail when it does not lie there.
    #[arg(long, conflicts_with_all = ["debug", "both"])]
    release: bool,

    /// Read the Debug Bundle, and fail when it does not lie there.
    #[arg(long, conflicts_with = "both")]
    debug: bool,

    /// Read both artifacts, and mark every Member whose payloads differ.
    #[arg(long)]
    both: bool,

    /// Print a Member that two parents reach once.
    #[arg(long)]
    dedup: bool,

    /// Print the flat member table instead of the Member Tree.
    #[arg(long)]
    flat: bool,
}

/// Reports the Bundle Defects of the Bundles of a project, and whether the
/// sources of their Members are current.
#[derive(Debug, Args)]
#[command(group = ArgGroup::new("target").required(true).args(["names", "all"]))]
struct Validate {
    /// Bundles to validate, each the path of its Bundle Config below the config
    /// root of the project, without the extension.
    #[arg(value_name = "NAME", num_args = 0..)]
    names: Vec<String>,

    /// Validate every Bundle of the project.
    #[arg(long)]
    all: bool,

    /// Read the Bundle file, and fail when it does not lie there.
    #[arg(long, conflicts_with_all = ["debug", "both"])]
    release: bool,

    /// Read the Debug Bundle, and fail when it does not lie there.
    #[arg(long, conflicts_with = "both")]
    debug: bool,

    /// Read both artifacts, and report each of them.
    #[arg(long)]
    both: bool,
}

/// A reason the program did not do what it was asked.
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
    /// A directory of the project does not list.
    #[error("the directory {path} does not list: {source}")]
    List {
        /// The directory that does not list.
        path: VfsPath,
        /// The reason the directory does not list.
        #[source]
        source: io::Error,
    },
    /// The Bundle path of a Bundle Config does not follow from its config path.
    #[error(transparent)]
    Mirror(#[from] AssetPathError),
    /// The walk of the config tree does not finish.
    #[error(transparent)]
    Walk(#[from] CookError),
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
    /// A Bundle does not open, so the command cannot tell what it holds.
    #[error("the Bundle {path} does not open: {source}")]
    Unreadable {
        /// The Bundle that does not open.
        path: VfsPath,
        /// The reason that it does not open.
        #[source]
        source: Box<BundleError>,
    },
    /// Neither artifact of a Bundle lies in the Output Tree.
    #[error("no Bundle lies at {path}, as a Bundle file or as a Debug Bundle")]
    Missing {
        /// The Bundle path that holds neither artifact.
        path: VfsPath,
    },
    /// The artifact of a Bundle that the caller asks for does not lie in the
    /// Output Tree.
    #[error("no {artifact} lies at {path}")]
    NoArtifact {
        /// The Bundle path that holds no such artifact.
        path: VfsPath,
        /// The artifact that the caller asks for.
        artifact: Artifact,
    },
    /// No Bundle of the Output Tree holds a Member of the name.
    #[error("no Bundle of the Output Tree holds a Member named {name}")]
    NoMember {
        /// The name that no Bundle answers.
        name: AssetName,
    },
    /// No Bundle of the Output Tree holds a Member of the Asset Id.
    #[error("no Bundle of the Output Tree holds a Member of the Asset Id {id}")]
    NoId {
        /// The Asset Id that no Bundle answers.
        id: AssetId,
    },
    /// Two Bundles of the Output Tree hold a Member of one name.
    #[error("two Bundles hold a Member named {name}: {first} and {second}")]
    NotUnique {
        /// The name that two Bundles answer.
        name: AssetName,
        /// The first Bundle that answers the name.
        first: VfsPath,
        /// The second Bundle that answers the name.
        second: VfsPath,
    },
    /// The operating system cannot watch a directory of the project.
    #[error("the directory {path} cannot be watched: {source}")]
    Watch {
        /// The directory that the operating system cannot watch.
        path: VfsPath,
        /// The reason that it cannot watch the directory.
        #[source]
        source: io::Error,
    },
    /// The Bundle that the caller names holds no such Member.
    #[error("the Bundle {path} holds no Member named {name}")]
    UnknownMember {
        /// The Bundle that the command reads.
        path: VfsPath,
        /// The Member that it does not hold.
        name: AssetName,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match &cli.command {
        Some(Command::Inspect(args)) => inspect(&cli, args),
        Some(Command::Validate(args)) => validate(&cli, args),
        Some(Command::Watch(args)) => watch(&cli, args),
        None => cook(&cli),
    };
    match result {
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
    let mode = if cli.debug {
        CookMode::Debug
    } else {
        CookMode::Release
    };
    let printer = Arc::new(if cli.json {
        Printer::document()
    } else {
        Printer::human()
    });
    let report = Arc::clone(&printer) as Arc<dyn CookReport>;
    let cooker = cooker(&project, cli, mode, selection, report);

    let outcome = cooker.cook();
    let errors: Vec<String> = match &outcome {
        Ok(()) => Vec::new(),
        Err(failures) => failures.iter().map(ToString::to_string).collect(),
    };
    for error in &errors {
        eprintln!("cook: {error}");
    }
    // A Debug cook keeps the Bundle of a Member that fails, so the cook itself
    // answers `Ok`. The contract of the program holds in both modes: a cook in
    // which any Member failed exits 1.
    let failed = printer.failed();
    printer.ended(if cli.debug { "debug" } else { "release" }, &errors);

    Ok(match outcome {
        Ok(()) if !failed => ExitCode::SUCCESS,
        Ok(()) | Err(_) => ExitCode::from(1),
    })
}

/// Returns the cooker of `project`, which cooks the Bundles that `selection`
/// names, in the Cook Mode `mode`, and reports through `report`.
fn cooker(
    project: &Project,
    cli: &Cli,
    mode: CookMode,
    selection: CookSelection,
    report: Arc<dyn CookReport>,
) -> AssetCooker {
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
    cooker
        .with_mode(mode)
        .with_selection(selection)
        .with_report(report)
}

/// Watches the project, and cooks it in Debug Cook Mode after every change.
///
/// # Errors
///
/// Returns a [ToolError] when the project does not open, or when the operating
/// system cannot watch it.
fn watch(cli: &Cli, args: &Watch) -> Result<ExitCode, ToolError> {
    let project = Project::open(&cli.project)?;
    let printer = Arc::new(if cli.json {
        Printer::lines()
    } else {
        Printer::human()
    });
    let cooker = cooker(&project, cli, CookMode::Debug, CookSelection::All, printer);

    watch::run(&project, args.debounce(), &cooker)
}

/// Returns the form of the output that `cli` asks for.
fn form(cli: &Cli) -> json::Form {
    if cli.json {
        json::Form::Machine
    } else {
        json::Form::Human
    }
}

/// Prints what `args` asks of the Bundle that it names, and gives the exit code
/// of the run.
///
/// # Errors
///
/// Returns a [ToolError] when the project does not open, when a Bundle Name or
/// an Asset Id answers nothing, when the Bundle Artifact that the command asks
/// for does not lie there, or when a Bundle does not open.
fn inspect(cli: &Cli, args: &Inspect) -> Result<ExitCode, ToolError> {
    let project = Project::open(&cli.project)?;
    let request = Request {
        name: args.name.as_deref(),
        asset: args.asset.as_deref(),
        forms: Forms::of(args.release, args.debug, args.both),
        dedup: args.dedup,
        view: if args.flat { View::Table } else { View::Tree },
        form: form(cli),
    };
    inspect::run(&project, &request)
}

/// Reports the Bundle Defects of the Bundles that `args` selects, and gives the
/// exit code of the run.
///
/// # Errors
///
/// Returns a [ToolError] when the project does not open, when a Bundle Name
/// answers no Bundle Config, when the Bundle Artifact that the command asks for
/// does not lie there, or when a path of the project does not hold.
fn validate(cli: &Cli, args: &Validate) -> Result<ExitCode, ToolError> {
    let project = Project::open(&cli.project)?;
    let request = validate::Request {
        names: &args.names,
        all: args.all,
        forms: Forms::of(args.release, args.debug, args.both),
        form: form(cli),
    };
    validate::run(&project, &request)
}
