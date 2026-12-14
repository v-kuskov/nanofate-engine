// SPDX-License-Identifier: GPL-3.0-or-later

//! The `validate` command: the Bundle Defects of the Bundles of a project, and
//! whether the sources of their Members are current.

use std::process::ExitCode;

use assets::BundleForm;
use assets_pipeline::{
    cook::mirrored_path,
    processor::ProcessorRegistry,
    validation::{Freshness, Report, Validator},
};
use vfs::VfsPath;

use crate::ToolError;
use crate::project::Project;

/// The Bundle Form that the command reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Forms {
    /// The Bundle file when it lies there, and the Debug Bundle otherwise.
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
    /// The Bundle Form to read.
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
        let form = form(project, path, request.forms);
        let report = validator.validate(config, path, form);
        sound = sound && report.sound();
        if index > 0 {
            text.push('\n');
        }
        text.push_str(&printed(&report));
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

/// Returns the Bundle Form that the command reads at `path`.
///
/// A forced form is read whether or not it lies there, so a form that the Output
/// Tree does not hold is a defect of the Bundle and not a usage error: the run
/// still reports every other Bundle that it names.
fn form(project: &Project, path: &VfsPath, forms: Forms) -> BundleForm {
    match forms {
        Forms::File => BundleForm::File,
        Forms::Debug => BundleForm::Debug,
        Forms::Default if project.holds_file(path) => BundleForm::File,
        Forms::Default => BundleForm::Debug,
    }
}

/// Returns the report of one Bundle: its header, one line per Bundle Defect, and
/// its freshness.
fn printed(report: &Report) -> String {
    let mut text = String::new();
    match report.form {
        Some(form) => text.push_str(&format!(
            "{form}  {}  members {}  stored {}  uncompressed {}\n",
            report.path, report.members, report.stored, report.uncompressed
        )),
        None => text.push_str(&format!("not opened  {}\n", report.path)),
    }
    for defect in &report.defects {
        text.push_str(&format!("defect  {defect}\n"));
    }
    text.push_str(&format!("freshness  {}\n", freshness(report)));
    text
}

/// Returns the freshness line of a report.
fn freshness(report: &Report) -> String {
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
        Freshness::NotChecked => match report.form {
            Some(BundleForm::File) => {
                String::from("not checked  a Release Bundle holds no Bundle Record")
            }
            Some(BundleForm::Debug) => {
                String::from("not checked  the Debug Bundle holds no Bundle Record")
            }
            None => String::from("not checked  the Bundle does not open"),
        },
    }
}
