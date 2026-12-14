// SPDX-License-Identifier: GPL-3.0-or-later

//! The `validate` command: the Bundle Defects of the Bundles of a project, and
//! whether the sources of their Members are current.

use std::process::ExitCode;

use assets_pipeline::{
    cook::mirrored_path,
    processor::ProcessorRegistry,
    validation::{Defect, Freshness, Report, Validator},
};
use vfs::VfsPath;

use crate::ToolError;
use crate::project::{Artifact, Project};

/// The artifact that the command reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Forms {
    /// The Debug Bundle when it lies there, and the Bundle file otherwise.
    Default,
    /// The Bundle file alone.
    File,
    /// The Debug Bundle alone.
    Debug,
}

/// What the `validate` command validates.
#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
    /// The Bundle Names to validate, or no name when `all` selects every Bundle.
    pub names: &'a [String],
    /// Whether every Bundle of the project is validated.
    pub all: bool,
    /// The artifact to read.
    pub forms: Forms,
}

/// Validates the Bundles that `request` selects, prints every Bundle Defect of
/// them, and gives the exit code of the run.
///
/// A named run and `--all` reach the same loop, so they cannot drift. Every
/// selected Bundle is reported, whatever the others hold, and the run exits 1
/// when any of them holds a defect and 0 when the project is sound.
///
/// # Errors
///
/// Returns a [ToolError] when the project does not open, when a Bundle Name
/// answers no Bundle Config, or when the Bundle path does not follow from a
/// config path.
pub fn run(project: &Project, request: &Request<'_>) -> Result<ExitCode, ToolError> {
    let targets = targets(project, request)?;
    let registry = ProcessorRegistry::new();
    let validator = Validator::new(project.vfs(), &registry);

    let mut text = String::new();
    let mut sound = true;
    for (index, (config, path)) in targets.iter().enumerate() {
        let artifact = artifact(project, path, request.forms);
        let opened = artifact.path(path)?;
        let text_of = if artifact == Artifact::Debug && !project.holds_debug(path) {
            // The reader serves the Bundle file beside a location that holds no
            // Debug Bundle, so the tool reports the artifact that the caller
            // asked for and not the one beside it.
            sound = false;
            absent(&opened, artifact)
        } else {
            let record = (artifact == Artifact::Debug).then(|| opened.clone());
            let report = validator.validate(config, &opened, record.as_ref());
            sound = sound && report.sound();
            printed(&report, artifact)
        };
        if index > 0 {
            text.push('\n');
        }
        text.push_str(&text_of);
    }
    print!("{text}");

    Ok(if sound {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

/// Returns the Bundle Config and the Bundle path of every Bundle that `request`
/// selects, ascending by config path.
///
/// # Errors
///
/// Returns a [ToolError] when a directory of the project does not list, when a
/// Bundle Name answers no Bundle Config, or when a Bundle path does not follow
/// from a config path.
fn targets(project: &Project, request: &Request<'_>) -> Result<Vec<(VfsPath, VfsPath)>, ToolError> {
    if request.all {
        return project.plans();
    }
    project
        .configs(request.names)?
        .into_iter()
        .map(|config| {
            let bundle = mirrored_path(project.config_root(), project.output_root(), &config)?;
            Ok((config, bundle))
        })
        .collect()
}

/// Returns the artifact of the Bundle at `path` that the command reads.
///
/// The reader serves whatever lies at the path that it is given, so the command
/// names the artifact that it reads and not the one that the reader would accept.
/// An artifact that the caller forces is read whether or not it lies there, so an
/// artifact that the Output Tree does not hold is a defect of the Bundle and not
/// a usage error: the run still reports every other Bundle that it names.
fn artifact(project: &Project, path: &VfsPath, forms: Forms) -> Artifact {
    match forms {
        Forms::File => Artifact::File,
        Forms::Debug => Artifact::Debug,
        Forms::Default if project.holds_debug(path) => Artifact::Debug,
        Forms::Default => Artifact::File,
    }
}

/// Returns the report of one Bundle: its header, one line per Bundle Defect, and
/// its freshness.
fn printed(report: &Report, artifact: Artifact) -> String {
    let mut text = String::new();
    if opened(report) {
        text.push_str(&format!(
            "{}  {}  members {}  stored {}  uncompressed {}\n",
            artifact.name(),
            report.path,
            report.members,
            report.stored,
            report.uncompressed
        ));
    } else {
        text.push_str(&format!("not opened  {}\n", report.path));
    }
    for defect in &report.defects {
        text.push_str(&format!("defect  {defect}\n"));
    }
    text.push_str(&format!("freshness  {}\n", freshness(report, artifact)));
    text
}

/// Returns the report of a Bundle whose Debug Bundle the Output Tree does not
/// hold.
///
/// A location that holds no Debug Bundle holds the Bundle file beside it, so the
/// reader would serve that file. The tool reports the artifact that the caller
/// asked for instead, and it checks no source because the Bundle does not open.
fn absent(path: &VfsPath, artifact: Artifact) -> String {
    format!(
        "not opened  {path}\ndefect  the Bundle does not open: no {artifact} lies at {path}\nfreshness  not checked  the Bundle does not open\n"
    )
}

/// Returns whether the Bundle that the report describes opened.
fn opened(report: &Report) -> bool {
    !report
        .defects
        .iter()
        .any(|defect| matches!(defect, Defect::Open { .. }))
}

/// Returns the freshness line of a report.
fn freshness(report: &Report, artifact: Artifact) -> String {
    match &report.freshness {
        Freshness::Checked { stale } if stale.is_empty() => {
            String::from("checked  every Member is current")
        }
        Freshness::Checked { stale } => {
            let members: Vec<String> = stale.iter().map(ToString::to_string).collect();
            format!(
                "checked  {} Members are not current: {}",
                stale.len(),
                members.join(", ")
            )
        }
        Freshness::NotChecked if !opened(report) => {
            String::from("not checked  the Bundle does not open")
        }
        Freshness::NotChecked => match artifact {
            Artifact::File => String::from("not checked  a Release Bundle holds no Bundle Record"),
            Artifact::Debug => String::from("not checked  the Debug Bundle holds no Bundle Record"),
        },
    }
}
