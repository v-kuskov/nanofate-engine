// SPDX-License-Identifier: GPL-3.0-or-later

//! The `validate` command: the Bundle Defects of the Bundles of a project, and
//! whether the sources of their Members are current.

use std::process::ExitCode;

use assets_pipeline::{
    cook::mirrored_path,
    processor::ProcessorRegistry,
    validation::{Defect, Freshness as Check, Member, Report, Validator},
};
use serde::Serialize;
use vfs::VfsPath;

use crate::ToolError;
use crate::json::{self, Form};
use crate::project::{Artifact, Project};

/// The command that a document names.
const COMMAND: &str = "validate";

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
        members: Vec<StaleMember>,
    },
    /// The artifact holds no Bundle Record, so the command checked no source.
    NotChecked {
        /// The reason that the command checked no source.
        reason: &'static str,
    },
}

/// One Member whose source no longer hashes as the Bundle Record says.
#[derive(Debug, Serialize)]
struct StaleMember {
    /// The Asset Id of the Member, in 32 hex characters.
    id: String,
    /// The name of the Member, when a Bundle names it.
    name: Option<String>,
}

impl StaleMember {
    /// Returns the Member that `member` describes.
    fn of(member: &Member) -> Self {
        Self {
            id: member.id.to_string(),
            name: member.name.clone(),
        }
    }

    /// Returns the text that the human report prints for the Member.
    fn text(&self) -> String {
        match &self.name {
            Some(name) => format!("{name} ({})", self.id),
            None => self.id.clone(),
        }
    }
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

    let mut sections = Vec::with_capacity(targets.len());
    for (config, path) in &targets {
        let artifact = artifact(project, path, request.forms);
        let opened = artifact.path(path)?;
        let section = if artifact == Artifact::Debug && !project.holds_debug(path) {
            // The reader serves the Bundle file beside a location that holds no
            // Debug Bundle, so the tool reports the artifact that the caller
            // asked for and not the one beside it.
            absent(&opened, artifact)
        } else {
            let record = (artifact == Artifact::Debug).then(|| opened.clone());
            let report = validator.validate(config, &opened, record.as_ref());
            printed(&report, artifact)
        };
        sections.push(section);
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

/// Returns the report of a Bundle whose Debug Bundle the Output Tree does not
/// hold.
///
/// A location that holds no Debug Bundle holds the Bundle file beside it, so the
/// reader would serve that file. The tool reports the artifact that the caller
/// asked for instead, and it checks no source because the Bundle does not open.
fn absent(path: &VfsPath, artifact: Artifact) -> Section {
    Section {
        form: artifact.name(),
        path: path.to_string(),
        opened: false,
        members: 0,
        stored: 0,
        uncompressed: 0,
        defects: vec![format!(
            "the Bundle does not open: no {artifact} lies at {path}"
        )],
        freshness: Freshness::NotChecked {
            reason: "the Bundle does not open",
        },
    }
}

/// Returns the freshness of the Members of the Bundle that `report` describes.
fn freshness(report: &Report, artifact: Artifact, opened: bool) -> Freshness {
    match &report.freshness {
        Check::Checked { stale } if stale.is_empty() => Freshness::Current,
        Check::Checked { stale } => Freshness::Stale {
            members: stale.iter().map(StaleMember::of).collect(),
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
                    .map(StaleMember::text)
                    .collect::<Vec<String>>()
                    .join(", ")
            ),
            Self::NotChecked { reason } => format!("not checked  {reason}"),
        }
    }
}
