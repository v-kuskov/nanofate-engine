// SPDX-License-Identifier: GPL-3.0-or-later

//! The collect phase: the walk over the config tree, the Root Asset that each
//! config resolves, and the invariants that hold across the whole project.

use std::collections::BTreeMap;

use assets::AssetId;
use vfs::{Vfs, VfsPath};

use crate::{
    bundle::{self, BundleConfig, RootAsset},
    dependency::source_id,
    processor::ProcessorRegistry,
};

use super::{
    CookError, CookFailures, CookMode,
    path::{child, debug_bundle_path, extension_of, mirrored_path},
};

/// The config tree, the Output Tree, and the Processor Registry that resolves
/// the processor of every Root Asset.
pub(super) struct Collect<'a> {
    pub(super) vfs: &'a Vfs,
    pub(super) config_root: &'a VfsPath,
    pub(super) output_root: &'a VfsPath,
    pub(super) registry: &'a ProcessorRegistry,
}

impl Collect<'_> {
    /// Returns the Bundle of every config of the tree, resolved, in walk order.
    ///
    /// # Errors
    ///
    /// Returns a [CookFailures] when the config tree does not list, when a name
    /// of the tree does not name a virtual path, when a config does not read or
    /// does not resolve, when two configs declare one root name, or when one
    /// bundle declares two roots of one Asset Id.
    ///
    /// The report holds one failure per config that does not read or does not
    /// resolve, in the order of the config paths, so a cook reports every config
    /// that it cannot resolve. The walk stops at once on a failure of the tree
    /// itself, and the plan stops at once on a failure that concerns the project
    /// and not one config.
    pub(super) fn plan(&self) -> Result<Plan, CookFailures> {
        let mut bundles = Vec::new();
        let mut failures = Vec::new();
        self.walk(self.config_root, &mut bundles, &mut failures)
            .map_err(CookFailures::one)?;
        let plan = Plan::new(bundles).map_err(CookFailures::one)?;
        CookFailures::report(failures).map(|()| plan)
    }

    /// Collects the Bundle of every config below `directory`.
    ///
    /// A config that does not resolve joins the failures under its own path, so
    /// the walk reaches every other config of the tree before it returns.
    fn walk(
        &self,
        directory: &VfsPath,
        bundles: &mut Vec<Bundle>,
        failures: &mut Vec<(VfsPath, CookError)>,
    ) -> Result<(), CookError> {
        let entries = self
            .vfs
            .read_dir(directory)
            .map_err(|source| CookError::List {
                path: directory.clone(),
                source,
            })?;

        for entry in entries {
            let path = child(directory, &entry.name)?;
            if entry.is_dir {
                self.walk(&path, bundles, failures)?;
            } else if extension_of(&path) == Some(bundle::EXTENSION) {
                match self.bundle(&path) {
                    Ok(bundle) => bundles.push(bundle),
                    Err(error) => failures.push((path, error)),
                }
            }
        }

        Ok(())
    }

    /// Returns the Bundle that the config file `config` declares.
    fn bundle(&self, config: &VfsPath) -> Result<Bundle, CookError> {
        let file = BundleConfig::load(self.vfs, config)?;
        let roots = file.roots(self.registry)?;
        let output = mirrored_path(self.config_root, self.output_root, config)?;
        let debug = debug_bundle_path(self.config_root, self.output_root, config)?;

        Ok(Bundle {
            config: config.clone(),
            output,
            debug,
            roots,
        })
    }
}

/// One Bundle of a plan: the config that declares it, the two forms that it
/// becomes, and the Root Assets that the config declares.
pub(super) struct Bundle {
    /// The Bundle Config file.
    pub(super) config: VfsPath,
    /// The Bundle file that the config becomes.
    pub(super) output: VfsPath,
    /// The Debug Bundle directory that the config becomes.
    pub(super) debug: VfsPath,
    /// The Root Assets of the config, in the order that it declares them.
    pub(super) roots: Vec<RootAsset>,
}

impl Bundle {
    /// Returns the path of the form that a cook of `mode` writes for this
    /// bundle.
    pub(super) fn form(&self, mode: CookMode) -> &VfsPath {
        match mode {
            CookMode::Release => &self.output,
            CookMode::Debug => &self.debug,
        }
    }
}

/// Every Bundle of the config tree, resolved.
///
/// A plan holds no two configs that declare one root name, and no bundle that
/// declares two roots of one Asset Id, so the build phase cannot give one name
/// two assets and cannot give one asset two payloads.
pub(super) struct Plan {
    /// The bundles, in the order that the cook walks the tree.
    pub(super) bundles: Vec<Bundle>,
}

impl Plan {
    /// Returns the plan of `bundles`.
    ///
    /// # Errors
    ///
    /// Returns [CookError::RootName] when two configs declare one root name, and
    /// [CookError::AssetId] when one bundle declares two roots of one Asset Id.
    fn new(bundles: Vec<Bundle>) -> Result<Self, CookError> {
        let mut names: BTreeMap<&str, &VfsPath> = BTreeMap::new();
        for bundle in &bundles {
            for root in &bundle.roots {
                if let Some(first) = names.insert(root.name(), &bundle.config) {
                    return Err(CookError::RootName {
                        name: root.name().to_owned(),
                        first: first.clone(),
                        second: bundle.config.clone(),
                    });
                }
            }
        }

        for bundle in &bundles {
            let mut ids: BTreeMap<AssetId, &str> = BTreeMap::new();
            for root in &bundle.roots {
                let id = source_id(root.source(), root.settings());
                if let Some(first) = ids.insert(id, root.name()) {
                    return Err(CookError::AssetId {
                        config: bundle.config.clone(),
                        id,
                        first: first.to_owned(),
                        second: root.name().to_owned(),
                    });
                }
            }
        }

        Ok(Self { bundles })
    }
}
