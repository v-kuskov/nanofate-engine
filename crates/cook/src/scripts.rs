// SPDX-License-Identifier: GPL-3.0-or-later

//! The Asset Script plans of one command run: the Asset Script executes once
//! for each Cook Mode whose artifact the command reads.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use assets_pipeline::cook::CookMode;
use assets_pipeline::processor::ProcessorRegistry;
use assets_pipeline::script::{self, PreparedScript, ScriptBundle};

use crate::ToolError;
use crate::project::Project;

/// The Asset Script plans of one command run, executed once for each Cook Mode
/// whose artifact the command reads.
#[derive(Debug)]
pub struct Scripts<'a> {
    project: &'a Project,
    registry: &'a ProcessorRegistry,
    plans: BTreeMap<CookMode, PreparedScript>,
}

impl<'a> Scripts<'a> {
    /// Returns the plans of `project`, with the Asset Script executed for no
    /// mode yet.
    #[must_use]
    pub fn new(project: &'a Project, registry: &'a ProcessorRegistry) -> Self {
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
    pub fn plan(&mut self, mode: CookMode) -> Result<&PreparedScript, ToolError> {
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
    pub fn declared(&mut self, mode: CookMode, name: &str) -> Result<&ScriptBundle, ToolError> {
        let script = self.project.script().clone();
        let plan = self.plan(mode)?;
        plan.bundle(name).ok_or(ToolError::UnknownBundle {
            name: name.to_owned(),
            script,
        })
    }

    /// Returns whether any plan that the run executed declares a Bundle of the
    /// Bundle Name `name`.
    #[must_use]
    pub fn declares(&self, name: &str) -> bool {
        self.plans.values().any(|plan| plan.bundle(name).is_some())
    }

    /// Returns the Bundle Name of every Bundle that the plans of the run
    /// declare, ascending.
    #[must_use]
    pub fn bundle_names(&self) -> BTreeSet<String> {
        self.plans
            .values()
            .flat_map(|plan| {
                plan.bundles()
                    .iter()
                    .map(|bundle| bundle.name().as_str().to_owned())
            })
            .collect()
    }
}
