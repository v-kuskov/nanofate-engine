// SPDX-License-Identifier: GPL-3.0-or-later

//! The collect phase: the walk over the config tree, the Root Asset that each
//! config resolves, and the invariants that hold across the whole project.

use std::{collections::BTreeMap, io};

use assets::AssetId;
use vfs::{Vfs, VfsPath};

use crate::{
    bundle::{self, BundleConfig, RootAsset},
    processor::ProcessorRegistry,
};

use super::{
    CookError, CookFailuresError, CookMode,
    path::{child, debug_bundle_path, extension_of, mirrored_path},
};

/// The walk over the config tree.
///
/// The walk is the one place that reads the tree: it is what tells a Bundle
/// Config from every other file, and what derives the Bundle and the Debug Bundle
/// that a config becomes. A cook and a command layer both take the configs of the
/// project from it, so neither of them walks the tree again and neither of them
/// restates a rule of it.
#[derive(Debug)]
pub struct Collect<'a> {
    vfs: &'a Vfs,
    config_root: &'a VfsPath,
    output_root: &'a VfsPath,
}

impl<'a> Collect<'a> {
    /// Creates the walk over the config tree at `config_root`, whose Bundle and
    /// Debug Bundle land below `output_root`.
    #[must_use]
    pub fn new(vfs: &'a Vfs, config_root: &'a VfsPath, output_root: &'a VfsPath) -> Self {
        Self {
            vfs,
            config_root,
            output_root,
        }
    }

    /// Returns the mirror of every Bundle Config of the config tree, ascending by
    /// config path.
    ///
    /// The walk resolves no config, so a config that a cook cannot cook is a
    /// mirror still: a caller reports the forms that the tree holds, and not only
    /// the forms that a cook can write.
    ///
    /// # Errors
    ///
    /// Returns a [CookError] when a directory of the config tree does not list,
    /// when a name of the tree does not name a virtual path, or when the Bundle
    /// path of a config does not follow from its config path.
    pub fn mirrors(&self) -> Result<Vec<Mirror>, CookError> {
        let mut configs = self.configs()?;
        configs.sort();
        configs
            .into_iter()
            .map(|config| self.mirror(config))
            .collect()
    }

    /// Returns the Bundle of every config of the tree, resolved against
    /// `registry`, in walk order.
    ///
    /// # Errors
    ///
    /// Returns a [CookFailuresError] when the config tree does not list, when a
    /// name of the tree does not name a virtual path, when a config does not read
    /// or does not resolve, when two configs declare one root name, or when one
    /// bundle declares two roots of one Asset Id.
    ///
    /// The report holds one failure per config that does not read or does not
    /// resolve, in the order of the config paths, so a cook reports every config
    /// that it cannot resolve. The walk stops at once on a failure of the tree
    /// itself, and the plan stops at once on a failure that concerns the project
    /// and not one config.
    pub(super) fn plan(&self, registry: &ProcessorRegistry) -> Result<Plan, CookFailuresError> {
        let mut bundles = Vec::new();
        let mut failures = Vec::new();
        for config in self.configs().map_err(CookFailuresError::one)? {
            let path = config.clone();
            match self
                .mirror(config)
                .and_then(|mirror| self.bundle(mirror, registry))
            {
                Ok(bundle) => bundles.push(bundle),
                Err(error) => failures.push((path, error)),
            }
        }
        let plan = Plan::new(bundles).map_err(CookFailuresError::one)?;
        CookFailuresError::report(failures).map(|()| plan)
    }

    /// Returns the Bundle Config of every config of the tree, in walk order.
    ///
    /// # Errors
    ///
    /// Returns a [CookError] when a directory of the config tree does not list,
    /// or when a name of the tree does not name a virtual path.
    fn configs(&self) -> Result<Vec<VfsPath>, CookError> {
        let mut configs = Vec::new();
        self.walk(self.config_root, &mut configs)?;
        Ok(configs)
    }

    /// Collects the Bundle Config of every file below `directory`.
    ///
    /// A config is a file whose extension is the extension of a config, and no
    /// other file of the tree is one. A config root that does not lie in the VFS
    /// holds no config, so a project that declares none cooks nothing.
    fn walk(&self, directory: &VfsPath, configs: &mut Vec<VfsPath>) -> Result<(), CookError> {
        let entries = match self.vfs.read_dir(directory) {
            Ok(entries) => entries,
            Err(source) if source.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(source) => {
                return Err(CookError::List {
                    path: directory.clone(),
                    source,
                });
            }
        };

        for entry in entries {
            let path = child(directory, &entry.name)?;
            if entry.is_dir {
                self.walk(&path, configs)?;
            } else if extension_of(&path) == Some(bundle::EXTENSION) {
                configs.push(path);
            }
        }

        Ok(())
    }

    /// Returns the Bundle Config `config` and the two forms that it becomes.
    ///
    /// # Errors
    ///
    /// Returns a [CookError] when the Bundle path of the config does not follow
    /// from its config path.
    fn mirror(&self, config: VfsPath) -> Result<Mirror, CookError> {
        Ok(Mirror {
            output: mirrored_path(self.config_root, self.output_root, &config)?,
            debug: debug_bundle_path(self.config_root, self.output_root, &config)?,
            config,
        })
    }

    /// Returns the Bundle of the config that `mirror` names.
    ///
    /// # Errors
    ///
    /// Returns a [CookError] when the config does not read or does not resolve.
    fn bundle(&self, mirror: Mirror, registry: &ProcessorRegistry) -> Result<Bundle, CookError> {
        let file = BundleConfig::load(self.vfs, mirror.config())?;
        let roots = file.roots(registry)?;

        Ok(Bundle { mirror, roots })
    }
}

/// One Bundle Config of the config tree, and the two forms that it becomes.
///
/// The Bundle and the Debug Bundle of a config mirror the path of that config
/// below the Output Tree, so one value names the config and both of the files
/// that a cook writes for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mirror {
    config: VfsPath,
    output: VfsPath,
    debug: VfsPath,
}

impl Mirror {
    /// Returns the Bundle Config file.
    #[must_use]
    pub fn config(&self) -> &VfsPath {
        &self.config
    }

    /// Returns the Bundle file that the config becomes.
    #[must_use]
    pub fn output(&self) -> &VfsPath {
        &self.output
    }

    /// Returns the Debug Bundle directory that the config becomes.
    #[must_use]
    pub fn debug(&self) -> &VfsPath {
        &self.debug
    }
}

/// One Bundle of a plan: the mirror of the config that declares it, and the Root
/// Assets that the config declares.
pub(super) struct Bundle {
    /// The Bundle Config file, and the two forms that it becomes.
    pub(super) mirror: Mirror,
    /// The Root Assets of the config, in the order that it declares them.
    pub(super) roots: Vec<RootAsset>,
}

impl Bundle {
    /// Returns the path of the form that a cook of `mode` writes for this
    /// bundle.
    pub(super) fn form(&self, mode: CookMode) -> &VfsPath {
        match mode {
            CookMode::Release => self.mirror.output(),
            CookMode::Debug => self.mirror.debug(),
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
                if let Some(first) = names.insert(root.name(), bundle.mirror.config()) {
                    return Err(CookError::RootName {
                        name: root.name().to_owned(),
                        first: first.clone(),
                        second: bundle.mirror.config().clone(),
                    });
                }
            }
        }

        for bundle in &bundles {
            let mut ids: BTreeMap<AssetId, &str> = BTreeMap::new();
            for root in &bundle.roots {
                let id = root.id();
                if let Some(first) = ids.insert(id, root.name()) {
                    return Err(CookError::AssetId {
                        config: bundle.mirror.config().clone(),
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
