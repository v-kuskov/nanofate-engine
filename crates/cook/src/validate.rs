// SPDX-License-Identifier: GPL-3.0-or-later

//! The `validate` command: the Bundle Defects of the Bundles of a project, and
//! whether the sources of their Members are current.

use std::process::ExitCode;

use assets_pipeline::{
    cook::{Collect, mirrored_path},
    processor::ProcessorRegistry,
    validation::{self, Defect, Freshness as Check, Member, Report, Validator},
};
use serde::Serialize;
use vfs::VfsPath;

use crate::ToolError;
use crate::json::{self, Form};
use crate::project::{Artifact, Forms, Project};

/// The command that a document names.
const COMMAND: &str = "validate";

/// What the `validate` command validates.
#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
    /// The Bundle Names to validate, or no name when `all` selects every Bundle.
    pub names: &'a [String],
    /// Whether every Bundle of the project is validated.
    pub all: bool,
    /// The Bundle Artifact to read.
    pub forms: Forms,
    /// The form of the output.
    pub form: Form,
}

/// The one document that a validation writes.
#[derive(Debug, Serialize)]
struct Document {
    /// The command that wrote the document.
    command: &'static str,
    /// Whether every Bundle that the command read is sound.
    sound: bool,
    /// The report of every Bundle that the command read.
    bundles: Vec<Section>,
}

/// The report of one Bundle.
#[derive(Debug, Serialize)]
struct Section {
    /// The artifact that the command read.
    form: &'static str,
    /// The path that the command read.
    path: String,
    /// Whether the Bundle opened.
    opened: bool,
    /// The number of Members of the Bundle.
    members: usize,
    /// The stored bytes of every Member.
    stored: u64,
    /// The uncompressed bytes of every Member.
    uncompressed: u64,
    /// Every Bundle Defect that the Bundle holds.
    defects: Vec<String>,
    /// Whether the sources of the Members are current.
    freshness: Freshness,
}

/// Whether the sources of the Members of one Bundle are current.
#[derive(Debug, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
enum Freshness {
    /// Every Member is current.
    Current,
    /// The Members whose sources no longer hash as the Bundle Record says.
    Stale {
        /// The Members that are not current.
        members: Vec<Member>,
    },
    /// The artifact holds no Bundle Record, so the command checked no source.
    NotChecked {
        /// The reason that the command checked no source.
        reason: &'static str,
    },
}

/// Validates the Bundles that `request` selects, prints every Bundle Defect of
/// them, and gives the exit code of the run.
///
/// A named run and `--all` reach the same loop, so they cannot drift. Every
/// selected Bundle is reported, whatever the others hold, and the run exits 1
/// when any of them holds a defect and 0 when the project is sound.
///
/// An artifact that the caller names and the Output Tree does not hold is a
/// usage error and not a Bundle Defect, so the run prints the report of every
/// other Bundle that it names and then exits 2.
///
/// # Errors
///
/// Returns a [ToolError] when the project does not open, when a Bundle Name
/// answers no Bundle Config, when an artifact that the caller names does not lie
/// in the Output Tree, or when the Bundle path does not follow from a config
/// path.
pub fn run(project: &Project, request: &Request<'_>) -> Result<ExitCode, ToolError> {
    let targets = targets(project, request)?;
    let registry = ProcessorRegistry::new();
    let validator = Validator::new(project.vfs(), &registry);

    let mut sections = Vec::with_capacity(targets.len());
    let mut absent = None;
    for (config, path) in &targets {
        let artifacts = match request.forms.artifacts(project, path) {
            Ok(artifacts) => artifacts,
            Err(error) => {
                // An artifact that the caller names and the Output Tree does not
                // hold is a usage error, so the run reports it after it has
                // reported every other Bundle that it names.
                absent.get_or_insert(error);
                continue;
            }
        };
        for artifact in artifacts {
            let opened = artifact.path(path)?;
            let freshness = validation::freshness(project.vfs(), &opened);
            let report = validator.validate(config, &opened, freshness);
            sections.push(printed(&report, artifact));
        }
    }

    let sound = sections.iter().all(Section::sound);
    let document = Document {
        command: COMMAND,
        sound,
        bundles: sections,
    };
    match request.form {
        Form::Human => print!("{}", document.text()),
        Form::Machine => json::write(&document),
    }

    if let Some(error) = absent {
        return Err(error);
    }
    Ok(if sound {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

/// Returns the Bundle Config and the Bundle path of every Bundle that `request`
/// selects, ascending by config path.
///
/// A run that names every Bundle takes its configs from the walk of the config
/// tree, so it reports the Bundle of a config that a cook cannot cook as well as
/// the Bundle of a config that it can.
///
/// # Errors
///
/// Returns a [ToolError] when a directory of the project does not list, when a
/// Bundle Name answers no Bundle Config, or when a Bundle path does not follow
/// from a config path.
fn targets(project: &Project, request: &Request<'_>) -> Result<Vec<(VfsPath, VfsPath)>, ToolError> {
    if request.all {
        let mirrors =
            Collect::new(project.vfs(), project.config_root(), project.output_root()).mirrors()?;
        return Ok(mirrors
            .into_iter()
            .map(|mirror| (mirror.config().clone(), mirror.output().clone()))
            .collect());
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

/// Returns the report of one Bundle: its header, its Bundle Defects and its
/// freshness.
fn printed(report: &Report, artifact: Artifact) -> Section {
    let opened = !report
        .defects
        .iter()
        .any(|defect| matches!(defect, Defect::Open { .. }));
    Section {
        form: artifact.name(),
        path: report.path.to_string(),
        opened,
        members: report.members,
        stored: report.stored,
        uncompressed: report.uncompressed,
        defects: report.defects.iter().map(ToString::to_string).collect(),
        freshness: freshness(report, artifact, opened),
    }
}

/// Returns the freshness of the Members of the Bundle that `report` describes.
fn freshness(report: &Report, artifact: Artifact, opened: bool) -> Freshness {
    match &report.freshness {
        Check::Checked { stale } if stale.is_empty() => Freshness::Current,
        Check::Checked { stale } => Freshness::Stale {
            members: stale.to_vec(),
        },
        Check::NotChecked if !opened => Freshness::NotChecked {
            reason: "the Bundle does not open",
        },
        Check::NotChecked => Freshness::NotChecked {
            reason: match artifact {
                Artifact::File => "a Release Bundle holds no Bundle Record",
                Artifact::Debug => "the Debug Bundle holds no Bundle Record",
            },
        },
    }
}

impl Document {
    /// Returns the human report of the document.
    fn text(&self) -> String {
        let mut text = String::new();
        for (index, section) in self.bundles.iter().enumerate() {
            if index > 0 {
                text.push('\n');
            }
            text.push_str(&section.text());
        }
        text
    }
}

impl Section {
    /// Returns whether the Bundle that the section reports is sound.
    fn sound(&self) -> bool {
        self.defects.is_empty()
    }

    /// Returns the human report of the section.
    fn text(&self) -> String {
        let mut text = String::new();
        if self.opened {
            text.push_str(&format!(
                "{}  {}  members {}  stored {}  uncompressed {}\n",
                self.form, self.path, self.members, self.stored, self.uncompressed
            ));
        } else {
            text.push_str(&format!("not opened  {}\n", self.path));
        }
        for defect in &self.defects {
            text.push_str(&format!("defect  {defect}\n"));
        }
        text.push_str(&format!("freshness  {}\n", self.freshness.text()));
        text
    }
}

impl Freshness {
    /// Returns the freshness line of the human report.
    fn text(&self) -> String {
        match self {
            Self::Current => String::from("checked  every Member is current"),
            Self::Stale { members } => format!(
                "checked  {} Members are not current: {}",
                members.len(),
                members
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<String>>()
                    .join(", ")
            ),
            Self::NotChecked { reason } => format!("not checked  {reason}"),
        }
    }
}
