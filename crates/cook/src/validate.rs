// SPDX-License-Identifier: GPL-3.0-or-later

//! The `validate` command: the Bundle Defects of the Bundles of a project, and
//! whether the sources of their Members are current.

use std::collections::BTreeSet;
use std::sync::Arc;

use assets_pipeline::{
    cook::Mirror,
    processor::ProcessorRegistry,
    script::ScriptPlan,
    validation::{self, Defect, Freshness as Check, Member, Report, Validator},
};
use serde::Serialize;
use vfs::Vfs;

use crate::ToolError;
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
}

/// The one document that a validation writes.
#[derive(Debug, Serialize)]
pub struct Document {
    /// The command that wrote the document.
    pub command: &'static str,
    /// Whether every Bundle that the command read is sound.
    pub sound: bool,
    /// The report of every Bundle that the command read.
    pub bundles: Vec<Section>,
}

/// The report of one Bundle.
#[derive(Debug, Serialize)]
pub struct Section {
    /// The artifact that the command read.
    pub form: &'static str,
    /// The path that the command read.
    pub path: String,
    /// Whether the Bundle opened.
    pub opened: bool,
    /// The number of Members of the Bundle.
    pub members: usize,
    /// The stored bytes of every Member.
    pub stored: u64,
    /// The uncompressed bytes of every Member.
    pub uncompressed: u64,
    /// Every Bundle Defect that the Bundle holds.
    pub defects: Vec<String>,
    /// Whether the sources of the Members are current.
    pub freshness: Freshness,
}

/// Whether the sources of the Members of one Bundle are current.
#[derive(Debug, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum Freshness {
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

/// The outcome of a validation: what the run reports, and what it refuses.
#[derive(Debug)]
pub enum Outcome {
    /// The run read every Bundle that it names, and the document reports them.
    Reported(Document),
    /// The run read every Bundle that it names, and refused an artifact that the
    /// caller named and that the Output Tree does not hold. The document reports
    /// every other Bundle of the run.
    Refused {
        /// The report of every Bundle that the run read.
        document: Document,
        /// The artifact that the caller named and that the Output Tree does not
        /// hold.
        reason: ToolError,
    },
    /// The run read no Bundle, because it could not resolve the Bundles that it
    /// names.
    Unresolved(ToolError),
}

/// Validates the Bundles that `request` selects, and gives the outcome of the
/// run.
///
/// A named run and `--all` reach the same loop, so they cannot drift. Every
/// selected Bundle is reported, whatever the others hold, and the document of
/// the run is sound when none of them holds a defect.
///
/// An artifact that the caller names and the Output Tree does not hold is a
/// usage error and not a Bundle Defect, so the run reports every other Bundle
/// that it names and answers the refusal beside that report.
pub fn run(project: &Project, request: &Request<'_>) -> Outcome {
    let registry = ProcessorRegistry::new();

    if project.script().is_some() {
        return validate_script(project, request, &registry);
    }

    let validator = Validator::new(project.vfs(), &registry);
    let targets = match targets(project, request) {
        Ok(targets) => targets,
        Err(error) => return Outcome::Unresolved(error),
    };

    let mut sections = Vec::with_capacity(targets.len());
    let mut absent = None;
    for mirror in &targets {
        let config = mirror.config();
        let path = mirror.output();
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
            let opened = match artifact.path(path) {
                Ok(opened) => opened,
                Err(error) => return Outcome::Unresolved(error),
            };
            let freshness = validation::freshness(project.vfs(), &opened);
            let report = validator.validate(config, &opened, freshness);
            sections.push(printed(&report, artifact));
        }
    }

    finish(sections, absent)
}

/// Validates the Bundles that an Asset Script declares and that `request`
/// selects.
///
/// The script runs once for each Cook Mode that the artifact forms of the run
/// read, so a plan that derives its Processor Settings from `DEBUG` matches the
/// artifact that it validates.
fn validate_script(
    project: &Project,
    request: &Request<'_>,
    registry: &ProcessorRegistry,
) -> Outcome {
    let script = project
        .script()
        .expect("a project of an Asset Script has one");
    let modes: &[bool] = match request.forms {
        Forms::File => &[false],
        Forms::Debug => &[true],
        Forms::Both | Forms::Default => &[false, true],
    };
    let mut plans: Vec<(bool, ScriptPlan, Arc<Vfs>)> = Vec::with_capacity(modes.len());
    for &debug in modes {
        match project.script_plan(registry, debug) {
            Ok(Some(plan)) => {
                let vfs = Arc::new(project.vfs().with_mounts(plan.mounts().iter().cloned()));
                plans.push((debug, plan, vfs));
            }
            Ok(None) => unreachable!("the project holds an Asset Script"),
            Err(error) => return Outcome::Unresolved(error),
        }
    }

    let names: Vec<String> = if request.all {
        let set: BTreeSet<String> = plans
            .iter()
            .flat_map(|(_, plan, _)| plan.bundles().iter().map(|bundle| bundle.name().to_owned()))
            .collect();
        set.into_iter().collect()
    } else {
        for name in request.names {
            if !plans
                .iter()
                .any(|(_, plan, _)| plan.bundles().iter().any(|bundle| bundle.name() == name))
            {
                return Outcome::Unresolved(ToolError::UnknownBundle {
                    name: name.clone(),
                    script: script.clone(),
                });
            }
        }
        request.names.to_vec()
    };

    let mut sections = Vec::with_capacity(names.len());
    let mut absent = None;
    for name in &names {
        let path = match project.output_path(name) {
            Ok(path) => path,
            Err(error) => return Outcome::Unresolved(error),
        };
        let artifacts = match request.forms.artifacts(project, &path) {
            Ok(artifacts) => artifacts,
            Err(error) => {
                absent.get_or_insert(error);
                continue;
            }
        };
        for artifact in artifacts {
            let debug = matches!(artifact, Artifact::Debug);
            let Some((_, plan, vfs)) = plans.iter().find(|(mode, _, _)| *mode == debug) else {
                continue;
            };
            let Some(bundle) = plan.bundles().iter().find(|bundle| bundle.name() == name) else {
                continue;
            };
            let opened = match artifact.path(&path) {
                Ok(opened) => opened,
                Err(error) => return Outcome::Unresolved(error),
            };
            let freshness = validation::freshness(vfs, &opened);
            let validator = Validator::new(vfs, registry);
            let report = validator.validate_roots(&opened, bundle.roots(), freshness);
            sections.push(printed(&report, artifact));
        }
    }
    finish(sections, absent)
}

/// Returns the outcome of a run that read `sections` and refused `absent`.
fn finish(sections: Vec<Section>, absent: Option<ToolError>) -> Outcome {
    let document = Document {
        command: COMMAND,
        sound: sections.iter().all(Section::sound),
        bundles: sections,
    };
    match absent {
        Some(reason) => Outcome::Refused { document, reason },
        None => Outcome::Reported(document),
    }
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
fn targets(project: &Project, request: &Request<'_>) -> Result<Vec<Mirror>, ToolError> {
    let collect = project.collect();
    if request.all {
        return Ok(collect.mirrors()?);
    }
    project
        .configs(request.names)?
        .into_iter()
        .map(|config| Ok(collect.mirror(config)?))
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

impl crate::json::Report for Document {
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
