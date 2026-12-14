// SPDX-License-Identifier: GPL-3.0-or-later

//! The collect phase: the walk over the config tree, the Root Asset that each
//! config resolves, and the invariants that hold across the whole project.

use std::{
    collections::{BTreeMap, BTreeSet},
    io,
};

use assets::file::EXTENSION as ASSET_EXTENSION;
use assets::{AssetId, debug};
use vfs::{Vfs, VfsPath};

use crate::{
    bundle::{self, BundleConfig, RootAsset},
    processor::ProcessorRegistry,
    script::ScriptBundle,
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
        let mut configs = self.configs(true)?;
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
        for config in self.configs(false).map_err(CookFailuresError::one)? {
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
    /// or when a name of the tree does not name a virtual path. A directory that
    /// does not lie in the VFS lists as empty only when `ignore_missing` is
    /// true.
    fn configs(&self, ignore_missing: bool) -> Result<Vec<VfsPath>, CookError> {
        let mut configs = Vec::new();
        self.walk(self.config_root, &mut configs, ignore_missing)?;
        Ok(configs)
    }

    /// Collects the Bundle Config of every file below `directory`.
    ///
    /// A config is a file whose extension is the extension of a config, and no
    /// other file of the tree is one. When `ignore_missing` is true, a directory
    /// that does not lie in the VFS holds no config, so a project that declares
    /// none lists as empty. When it is false, the walk reports the missing
    /// directory as a failure of the tree, so a cook cannot mistake a missing
    /// config root for an empty project and sweep the Output Tree.
    fn walk(
        &self,
        directory: &VfsPath,
        configs: &mut Vec<VfsPath>,
        ignore_missing: bool,
    ) -> Result<(), CookError> {
        let entries = match self.vfs.read_dir(directory) {
            Ok(entries) => entries,
            Err(source) if ignore_missing && source.kind() == io::ErrorKind::NotFound => {
                return Ok(());
            }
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
                self.walk(&path, configs, ignore_missing)?;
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
    pub fn mirror(&self, config: VfsPath) -> Result<Mirror, CookError> {
        let output = mirrored_path(self.config_root, self.output_root, &config)?;
        let debug = debug_bundle_path(self.config_root, self.output_root, &config)?;
        let name = bundle_name(self.output_root, &output);
        Ok(Mirror {
            name,
            output,
            debug,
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

/// The walk over the Output Tree.
///
/// The walk is the one place that reads the Output Tree as a cabinet of Bundle
/// Artifacts: it knows that a Debug Bundle is a directory that holds a Name
/// Index and that a Bundle file carries the extension of a Bundle, so a tool
/// that lists the Bundles of the Output Tree reads them here and restates no
/// rule of the output layout.
#[derive(Debug)]
pub struct OutputTree<'a> {
    vfs: &'a Vfs,
    output_root: &'a VfsPath,
}

impl<'a> OutputTree<'a> {
    /// Creates the walk over the Output Tree at `output_root`.
    #[must_use]
    pub fn new(vfs: &'a Vfs, output_root: &'a VfsPath) -> Self {
        Self { vfs, output_root }
    }

    /// Returns the Bundle path of every Bundle that the Output Tree holds, in
    /// both of its forms, ascending by path.
    ///
    /// A Debug Bundle is a directory that holds a Name Index, so the walk reports
    /// the Bundle path of that directory and not the directory itself, and a name
    /// reaches the same Bundle whichever form of it lies in the Output Tree.
    ///
    /// # Errors
    ///
    /// Returns a [CookError] when a directory of the Output Tree does not list,
    /// or when a path that it holds does not name a virtual path.
    pub fn bundles(&self) -> Result<Vec<VfsPath>, CookError> {
        let mut found = BTreeSet::new();
        self.walk(self.output_root, &mut found)?;
        Ok(found
            .into_iter()
            .filter(|path| extension_of(path) == Some(ASSET_EXTENSION))
            .collect())
    }

    /// Collects every file that lies below `directory` into `found`, and the
    /// Bundle path of every directory that holds a Debug Bundle.
    fn walk(&self, directory: &VfsPath, found: &mut BTreeSet<VfsPath>) -> Result<(), CookError> {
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
                if debug::holds(self.vfs, &path) {
                    let text = format!("{}.{ASSET_EXTENSION}", path.as_str());
                    let bundle = VfsPath::new(&text)
                        .map_err(|source| CookError::Path { path: text, source })?;
                    found.insert(bundle);
                }
                self.walk(&path, found)?;
            } else {
                found.insert(path);
            }
        }
        Ok(())
    }
}

/// One Bundle of a plan and the two forms that it becomes.
///
/// A Bundle Config mirrors the path of that config below the Output Tree, and an
/// Asset Script names a Bundle by its Bundle Name. One value names the Bundle,
/// the file that the cook read, and both of the files that a cook writes for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mirror {
    name: String,
    config: VfsPath,
    output: VfsPath,
    debug: VfsPath,
}

impl Mirror {
    /// Returns the Bundle Name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the file that declares the Bundle.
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
    /// Returns the plan of the Bundles that an Asset Script declares.
    ///
    /// # Errors
    ///
    /// Returns a [CookError] when a Bundle Name does not name a Bundle path,
    /// when two Bundles declare one root name, or when one Bundle declares two
    /// roots of one Asset Id.
    pub(super) fn from_script(
        vfs: &Vfs,
        script: &VfsPath,
        output_root: &VfsPath,
        declared: Vec<ScriptBundle>,
    ) -> Result<Self, CookError> {
        let mut bundles = Vec::with_capacity(declared.len());
        for bundle in declared {
            let (name, roots) = bundle.into_parts();
            let mirror = script_mirror(script, output_root, &name)?;
            for root in &roots {
                if let Err(error) = vfs.load(root.source()) {
                    return Err(CookError::UnservedSource {
                        source: root.source().clone(),
                        config: script.to_owned(),
                        error,
                    });
                }
            }
            bundles.push(Bundle { mirror, roots });
        }
        Self::new(bundles)
    }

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

/// Returns the Bundle Name of the Bundle at `output` below `output_root`.
fn bundle_name(output_root: &VfsPath, output: &VfsPath) -> String {
    let root = output_root.as_str().trim_end_matches('/');
    let relative = output
        .as_str()
        .strip_prefix(root)
        .unwrap_or(output.as_str());
    let relative = relative.strip_prefix('/').unwrap_or(relative);
    relative
        .strip_suffix(&format!(".{ASSET_EXTENSION}"))
        .unwrap_or(relative)
        .to_owned()
}

/// Returns the Mirror of the Bundle that an Asset Script declares under `name`.
fn script_mirror(script: &VfsPath, output_root: &VfsPath, name: &str) -> Result<Mirror, CookError> {
    let root = output_root.as_str().trim_end_matches('/');
    let file = format!("{root}/{name}.{ASSET_EXTENSION}");
    let output = VfsPath::new(&file).map_err(|source| CookError::Path { path: file, source })?;
    let directory = format!("{root}/{name}");
    let debug = VfsPath::new(&directory).map_err(|source| CookError::Path {
        path: directory,
        source,
    })?;
    Ok(Mirror {
        name: name.to_owned(),
        config: script.to_owned(),
        output,
        debug,
    })
}
