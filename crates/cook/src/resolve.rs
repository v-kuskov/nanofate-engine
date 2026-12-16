// SPDX-License-Identifier: GPL-3.0-or-later

//! Artifact resolution for the commands of the tool: the Target of a Bundle
//! Name, the Bundle Artifacts that a form selects, and the Asset Script plans
//! of the Cook Modes that a command reads.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use assets_pipeline::cook::CookMode;
use assets_pipeline::processor::ProcessorRegistry;
use assets_pipeline::script::{self, BundleName, PreparedScript, ScriptBundle, ScriptError};
use vfs::VfsPath;

use crate::ToolError;
use crate::project::{Artifact, Forms, Project, Target};

/// The resolver of one command run: it reaches the Target and the Bundle
/// Artifacts of a Bundle Name, and holds the Asset Script plan of every Cook
/// Mode whose artifact the command reads.
#[derive(Debug)]
pub(crate) struct Resolver<'a> {
    project: &'a Project,
    registry: &'a ProcessorRegistry,
    plans: BTreeMap<CookMode, PreparedScript>,
}

impl<'a> Resolver<'a> {
    /// Returns a resolver over `project`, with the Asset Script executed for no
    /// Cook Mode yet.
    pub(crate) fn new(project: &'a Project, registry: &'a ProcessorRegistry) -> Self {
        Self {
            project,
            registry,
            plans: BTreeMap::new(),
        }
    }

    /// Returns the plan of the Cook Mode `mode`, executing the Asset Script for
    /// that mode when the command reads one artifact of it for the first time.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when the Asset Script does not read, does not
    /// execute, or does not declare a valid plan.
    pub(crate) fn plan(&mut self, mode: CookMode) -> Result<&PreparedScript, ToolError> {
        if !self.plans.contains_key(&mode) {
            let plan = script::execute(
                Arc::clone(self.project.vfs()),
                self.project.script(),
                self.registry,
                mode,
            )?;
            self.plans.insert(mode, plan);
        }
        Ok(self
            .plans
            .get(&mode)
            .expect("the plan of the mode is inserted"))
    }

    /// Returns the Bundle that the Asset Script declares under the Bundle Name
    /// `name` in the plan of the Cook Mode `mode`.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when the Asset Script does not read, does not
    /// execute, or does not declare a valid plan, and when the script declares
    /// no Bundle named `name`.
    pub(crate) fn declared(
        &mut self,
        mode: CookMode,
        name: &str,
    ) -> Result<&ScriptBundle, ToolError> {
        let script = self.project.script().clone();
        let plan = self.plan(mode)?;
        plan.bundle(name).ok_or(ToolError::UnknownBundle {
            name: name.to_owned(),
            script,
        })
    }

    /// Returns whether any plan that the run executed declares a Bundle of the
    /// Bundle Name `name`.
    pub(crate) fn declares(&self, name: &str) -> bool {
        self.plans.values().any(|plan| plan.bundle(name).is_some())
    }

    /// Returns the Bundle Name of every Bundle that the plans of the run
    /// declare, ascending.
    pub(crate) fn bundle_names(&self) -> BTreeSet<String> {
        self.plans
            .values()
            .flat_map(|plan| {
                plan.bundles()
                    .iter()
                    .map(|bundle| bundle.name().as_str().to_owned())
            })
            .collect()
    }

    /// Returns the Target of the Bundle Name `name`: the Bundle Name and the
    /// Bundle path that it reaches in the Output Tree.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when `name` is not an asset bundle name, and when
    /// the path of the Bundle does not hold a virtual path.
    pub(crate) fn target(&self, name: &str) -> Result<Target, ToolError> {
        target(self.project, name)
    }

    /// Returns the Bundle path of every Bundle that the Output Tree holds, in
    /// both of its forms, ascending by path.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when a directory of the Output Tree does not list,
    /// or when a path that it holds does not name a virtual path.
    pub(crate) fn bundles(&self) -> Result<Vec<VfsPath>, ToolError> {
        self.project.bundles()
    }

    /// Returns the artifacts that a command reads for the Bundle at `path`, in
    /// the order that it reads them.
    ///
    /// A form that the caller names is read whether or not it lies there, so an
    /// artifact that the Output Tree does not hold is a usage error and not a
    /// defect of the Bundle. A default read asks for no artifact of its own, so
    /// it answers the Debug Bundle when one lies there and the Bundle file
    /// otherwise.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when an artifact that the caller names does not
    /// lie in the Output Tree, and when neither artifact of a default read lies
    /// there.
    pub(crate) fn artifacts(
        &self,
        forms: Forms,
        path: &VfsPath,
    ) -> Result<Vec<Artifact>, ToolError> {
        match forms {
            Forms::File => Ok(vec![held(self.project, path, Artifact::File)?]),
            Forms::Debug => Ok(vec![held(self.project, path, Artifact::Debug)?]),
            Forms::Both => Ok(vec![
                held(self.project, path, Artifact::File)?,
                held(self.project, path, Artifact::Debug)?,
            ]),
            Forms::Default if self.project.holds_debug(path) => Ok(vec![Artifact::Debug]),
            Forms::Default if self.project.holds_file(path) => Ok(vec![Artifact::File]),
            Forms::Default => Err(ToolError::Missing { path: path.clone() }),
        }
    }

    /// Returns the Target that the Bundle Name `name` reaches and the artifacts
    /// that `forms` reads for it.
    ///
    /// When the requested artifact does not lie in the Output Tree, the name is
    /// checked against the Asset Script first, so an undeclared Bundle Name is
    /// refused before the missing artifact is reported.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when the name is not a Bundle Name, when its Bundle
    /// path does not hold, when the Asset Script does not declare a Bundle named
    /// `name`, and when the requested artifact does not lie in the Output Tree.
    pub(crate) fn named(
        &mut self,
        name: &str,
        forms: Forms,
    ) -> Result<(Target, Vec<Artifact>), ToolError> {
        let target = self.target(name)?;
        match self.artifacts(forms, target.path()) {
            Ok(artifacts) => Ok((target, artifacts)),
            Err(error) => {
                self.declared(fallback_mode(forms), name)?;
                Err(error)
            }
        }
    }

    /// Resolves every Bundle that a validation selects to its Target and its
    /// Bundle Artifacts once, and executes the Asset Script for the Cook Modes
    /// whose artifacts the run reads.
    ///
    /// A named run resolves the targets that it names and checks each name
    /// against the Asset Script before it answers a missing artifact. An `all`
    /// run reads the Output Tree for the Cook Modes it reads, and then resolves
    /// every Bundle that the Asset Script declares.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when a Bundle Name is not an asset bundle name,
    /// when a Bundle path does not hold a virtual path, when the Output Tree
    /// does not list, when the Asset Script does not declare a valid plan, and
    /// when the Asset Script declares no Bundle named by the caller.
    pub(crate) fn selected(
        &mut self,
        names: &[String],
        all: bool,
        forms: Forms,
    ) -> Result<Vec<Selection>, ToolError> {
        let fallback = fallback_mode(forms);
        if all {
            let mut modes = BTreeSet::new();
            for path in self.project.bundles()? {
                if let Ok(artifacts) = self.artifacts(forms, &path) {
                    modes.extend(artifacts.into_iter().map(Artifact::mode));
                }
            }
            self.plan_modes(modes, fallback)?;
            let mut resolved = Vec::new();
            for name in self.bundle_names() {
                let target = self.target(&name)?;
                let artifacts = self.artifacts(forms, target.path());
                resolved.push((target, artifacts));
            }
            return Ok(resolved);
        }

        let mut resolved = Vec::with_capacity(names.len());
        for name in names {
            let target = self.target(name)?;
            let artifacts = self.artifacts(forms, target.path());
            resolved.push((target, artifacts));
        }
        let mut modes = BTreeSet::new();
        for (_, artifacts) in &resolved {
            if let Ok(artifacts) = artifacts {
                modes.extend(artifacts.iter().map(|artifact| artifact.mode()));
            }
        }
        self.plan_modes(modes, fallback)?;
        for name in names {
            if !self.declares(name) {
                return Err(ToolError::UnknownBundle {
                    name: name.clone(),
                    script: self.project.script().clone(),
                });
            }
        }
        Ok(resolved)
    }

    /// Executes the Asset Script for every Cook Mode of `modes`, and for the
    /// `fallback` mode when `modes` holds none.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when the Asset Script does not read, does not
    /// execute, or does not declare a valid plan.
    fn plan_modes(
        &mut self,
        mut modes: BTreeSet<CookMode>,
        fallback: CookMode,
    ) -> Result<(), ToolError> {
        if modes.is_empty() {
            modes.insert(fallback);
        }
        for mode in modes {
            self.plan(mode)?;
        }
        Ok(())
    }

    /// Executes the Asset Script once for the Cook Mode `mode`, and checks
    /// that the plan declares every Bundle Name of `names` when `all` is
    /// false.
    ///
    /// A script failure stays in the outcome for the
    /// [cook](crate::prepare_cook) caller to report, so an undeclared name is
    /// refused only when the script succeeds.
    ///
    /// # Errors
    ///
    /// Returns a [ToolError] when the Asset Script declares no Bundle named by
    /// `names`.
    fn prepare(
        &self,
        mode: CookMode,
        names: &[String],
        all: bool,
    ) -> Result<Result<PreparedScript, ScriptError>, ToolError> {
        let outcome = script::execute(
            Arc::clone(self.project.vfs()),
            self.project.script(),
            self.registry,
            mode,
        );
        if let Ok(plan) = &outcome
            && !all
        {
            for name in names {
                if plan.bundle(name).is_none() {
                    return Err(ToolError::UnknownBundle {
                        name: name.clone(),
                        script: self.project.script().clone(),
                    });
                }
            }
        }
        Ok(outcome)
    }
}

/// Executes the Asset Script once for a cook of `mode`, and returns its outcome
/// for the [AssetCooker](assets_pipeline::cook::AssetCooker).
///
/// When `all` is false, a script that declares no Bundle named by `names` is
/// refused before the cook.
///
/// # Errors
///
/// Returns a [ToolError] when the Asset Script declares no Bundle named by
/// `names`.
pub fn prepare_cook(
    project: &Project,
    registry: &ProcessorRegistry,
    mode: CookMode,
    names: &[String],
    all: bool,
) -> Result<Result<PreparedScript, ScriptError>, ToolError> {
    Resolver::new(project, registry).prepare(mode, names, all)
}

/// One resolved Bundle: the Target and the artifacts that the run reads for it,
/// or the reason that the artifact does not resolve.
pub(crate) type Selection = (Target, Result<Vec<Artifact>, ToolError>);

/// Returns the Target of the Bundle Name `name`: the Bundle Name and the
/// Bundle path that it reaches in the Output Tree.
///
/// # Errors
///
/// Returns a [ToolError] when `name` is not an asset bundle name, and when the
/// path of the Bundle does not hold a virtual path.
pub(crate) fn target(project: &Project, name: &str) -> Result<Target, ToolError> {
    let name = BundleName::new(name).map_err(|source| ToolError::Invalid {
        name: name.to_owned(),
        source,
    })?;
    let path = project.output_path(&name)?;
    Ok(Target::new(name, path))
}

/// Returns the Cook Mode whose plan checks a request of `forms`, when the
/// artifact that it asks for does not lie in the Output Tree.
const fn fallback_mode(forms: Forms) -> CookMode {
    match forms {
        Forms::Debug => CookMode::Debug,
        _ => CookMode::Release,
    }
}

/// Returns `artifact` of the Bundle at `path`.
///
/// # Errors
///
/// Returns a [ToolError] when the Output Tree does not hold `artifact`.
fn held(project: &Project, path: &VfsPath, artifact: Artifact) -> Result<Artifact, ToolError> {
    if artifact.holds(project, path) {
        Ok(artifact)
    } else {
        Err(ToolError::NoArtifact {
            path: path.clone(),
            artifact,
        })
    }
}
