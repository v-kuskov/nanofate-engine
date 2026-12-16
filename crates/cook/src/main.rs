// SPDX-License-Identifier: GPL-3.0-or-later

//! The cook program: the command line of the cook tool.

use std::{num::NonZeroUsize, path::PathBuf, process::ExitCode, sync::Arc, time::Duration};

use assets_pipeline::cook::{AssetCooker, CookMode, CookReport, CookSelection};
use assets_pipeline::processor::ProcessorRegistry;
use assets_pipeline::script;
use clap::{ArgGroup, Args, Parser, Subcommand};
use cook::{
    ToolError,
    inspect::{self, Request, View},
    json::{self, Form},
    logger,
    project::{Forms, Project},
    report::Printer,
    validate,
};

/// Cooks the Bundles of a project, and prints what a Bundle holds.
///
/// A Bundle Name is the name that the Asset Script declares with `build`. The
/// program executes the Asset Script and resolves every name that it is given
/// against the plan, so a name that the plan declares nothing about cooks
/// nothing.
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
    /// Bundles to cook, each the Bundle Name that the Asset Script declares.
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

    /// The project root, which holds the Asset Script and the content.
    #[arg(long, global = true, value_name = "DIR", default_value = ".")]
    project: PathBuf,

    /// The build script to use in place of assets.lua at the project root.
    #[arg(long, global = true, value_name = "PATH")]
    script: Option<String>,

    /// Write the machine-readable form on the standard output, which holds no
    /// progress line and no color.
    #[arg(long, global = true)]
    json: bool,

    /// Print the log of the tool at debug level and above on the standard error.
    #[arg(long, global = true, conflicts_with = "quiet")]
    verbose: bool,

    /// Print no log message.
    #[arg(long, global = true, conflicts_with = "verbose")]
    quiet: bool,

    /// The command to run, or none to cook the Bundles of the project.
    #[command(subcommand)]
    command: Option<Command>,
}

impl Cli {
    /// Returns the log level that the command line asks for.
    ///
    /// A run without either flag prints the warnings and the errors of the
    /// content pipeline, so a warning that the pipeline raises reaches the user.
    fn log_level(&self) -> log::LevelFilter {
        if self.verbose {
            log::LevelFilter::Debug
        } else if self.quiet {
            log::LevelFilter::Off
        } else {
            log::LevelFilter::Warn
        }
    }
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
    /// content, the Asset Script or a Build Script, and write no Bundle file.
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
    /// The Bundle to inspect, by the Bundle Name that the Asset Script declares.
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
    /// Bundles to validate, each the Bundle Name that the Asset Script declares.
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

fn main() -> ExitCode {
    let cli = Cli::parse();
    logger::init(cli.log_level());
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
/// does not name a virtual path, or when the Thread Pool of the cook does not
/// start.
fn cook(cli: &Cli) -> Result<ExitCode, ToolError> {
    let project = Project::open_with_script(&cli.project, cli.script.as_deref())?;
    let mode = if cli.debug {
        CookMode::Debug
    } else {
        CookMode::Release
    };
    let registry = Arc::new(ProcessorRegistry::new());
    let script = script::execute(Arc::clone(project.vfs()), project.script(), &registry, mode);
    if let Ok(plan) = &script
        && !cli.all
    {
        for name in &cli.names {
            if plan.bundle(name).is_none() {
                return Err(ToolError::UnknownBundle {
                    name: name.clone(),
                    script: project.script().clone(),
                });
            }
        }
    }
    let selection = if cli.all {
        CookSelection::All
    } else {
        CookSelection::named(cli.names.clone())
    };
    let printer = Arc::new(if cli.json {
        Printer::document()
    } else {
        Printer::human()
    });
    let report = Arc::clone(&printer) as Arc<dyn CookReport>;
    let cooker =
        cooker(&project, cli, registry, mode, selection, report)?.with_prepared_script(script);

    let outcome = cooker.cook();
    let errors: Vec<String> = match &outcome {
        Ok(_) => Vec::new(),
        Err(failures) => failures.iter().map(ToString::to_string).collect(),
    };
    for error in &errors {
        eprintln!("cook: {error}");
    }
    printer.ended(if cli.debug { "debug" } else { "release" }, &errors);

    // A Debug cook keeps the Bundle of a Member that fails, so the cook answers
    // `Ok` with the Member in its outcome. The contract of the program holds in
    // both modes: a cook in which any Member failed exits 1.
    Ok(match outcome {
        Ok(outcome) if outcome.failed_members().is_empty() => ExitCode::SUCCESS,
        Ok(_) | Err(_) => ExitCode::from(1),
    })
}

/// Returns the cooker of `project`, which cooks the Bundles that `selection`
/// names, in the Cook Mode `mode`, and reports through `report`.
///
/// # Errors
///
/// Returns a [ToolError] when the Thread Pool of the cooker does not start.
fn cooker(
    project: &Project,
    cli: &Cli,
    registry: Arc<ProcessorRegistry>,
    mode: CookMode,
    selection: CookSelection,
    report: Arc<dyn CookReport>,
) -> Result<AssetCooker, ToolError> {
    let cooker = match cli.workers {
        Some(workers) => AssetCooker::with_workers(
            Arc::clone(project.vfs()),
            project.script().clone(),
            project.output_root().clone(),
            registry,
            workers,
        ),
        None => AssetCooker::new(
            Arc::clone(project.vfs()),
            project.script().clone(),
            project.output_root().clone(),
            registry,
        ),
    }?;
    Ok(cooker
        .with_mode(mode)
        .with_selection(selection)
        .with_report(report))
}

/// Watches the project, and cooks it in Debug Cook Mode after every change.
///
/// # Errors
///
/// Returns a [ToolError] when the project does not open, when the Thread Pool of
/// the cook does not start, or when the operating system cannot watch it.
fn watch(cli: &Cli, args: &Watch) -> Result<ExitCode, ToolError> {
    let project = Project::open_with_script(&cli.project, cli.script.as_deref())?;
    let printer = Arc::new(if cli.json {
        Printer::lines()
    } else {
        Printer::human()
    });
    let registry = Arc::new(ProcessorRegistry::new());
    let cooker = cooker(
        &project,
        cli,
        registry,
        CookMode::Debug,
        CookSelection::All,
        printer,
    )?;

    cook::watch::run(&project, args.debounce(), &cooker)
}

/// Returns the form of the output that `cli` asks for.
fn form(cli: &Cli) -> Form {
    if cli.json { Form::Machine } else { Form::Human }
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
    let project = Project::open_with_script(&cli.project, cli.script.as_deref())?;
    let request = Request {
        name: args.name.as_deref(),
        asset: args.asset.as_deref(),
        forms: Forms::of(args.release, args.debug, args.both),
        dedup: args.dedup,
        view: if args.flat { View::Table } else { View::Tree },
    };
    json::print(form(cli), &inspect::run(&project, &request)?);
    Ok(ExitCode::SUCCESS)
}

/// Reports the Bundle Defects of the Bundles that `args` selects, and gives the
/// exit code of the run.
///
/// # Errors
///
/// Returns a [ToolError] when the project does not open, when a Bundle Name
/// answers no Asset Script declaration, when the Bundle Artifact that the command
/// asks for does not lie there, or when a path of the project does not hold.
fn validate(cli: &Cli, args: &Validate) -> Result<ExitCode, ToolError> {
    let project = Project::open_with_script(&cli.project, cli.script.as_deref())?;
    let request = validate::Request {
        names: &args.names,
        all: args.all,
        forms: Forms::of(args.release, args.debug, args.both),
    };
    let (document, refusal) = match validate::run(&project, &request) {
        validate::Outcome::Reported(document) => (document, None),
        validate::Outcome::Refused { document, reason } => (document, Some(reason)),
        validate::Outcome::Unresolved(reason) => return Err(reason),
    };
    json::print(form(cli), &document);
    if let Some(reason) = refusal {
        return Err(reason);
    }
    Ok(if document.sound {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}
