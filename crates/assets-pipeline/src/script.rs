// SPDX-License-Identifier: GPL-3.0-or-later

//! The Asset Script: the Lua 5.5 script that declares the Bundles of a project.
//!
//! The script runs once in a fresh Lua state with the current directory at the
//! project root. It receives the global `Cook` table, which names the processors
//! of the Processor Registry, the global `mount` function, which records one
//! Mount declaration, the global `build` function, which records one Bundle and
//! its Root Declarations, and the global `DEBUG`, which is true under a Debug
//! cook and false under a Release cook. The script records data and the state
//! drops before the declarations resolve against the VFS and the registry.

use std::{cell::RefCell, collections::BTreeMap, io, path::Path, rc::Rc, string::FromUtf8Error};

use assets::AssetId;
use mlua::{Lua, Table, Value};
use thiserror::Error;
use vfs::{Mount, Vfs, VfsPath};

use crate::{
    bundle::RootAsset,
    processor::{ProcessorRegistry, SettingValue, SettingsError},
};

/// The name of the Asset Script at the project root.
pub const ASSET_SCRIPT: &str = "assets.lua";

/// The directory of Build Scripts, below the project root.
pub const BUILD_SCRIPTS: &str = "build-scripts";

/// A Bundle Name that an Asset Script declares with `build`.
///
/// A Bundle Name is an asset bundle name and not a path: it names one Bundle
/// and holds no path separator. The name resolves to the Bundle file and the
/// Debug Bundle below the Output Tree.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BundleName(String);

impl BundleName {
    /// Returns a Bundle Name of `name`.
    ///
    /// # Errors
    ///
    /// Returns a [BundleNameError] when `name` is empty, holds a path separator,
    /// or holds a byte that an asset bundle name cannot carry.
    pub fn new(name: impl AsRef<str>) -> Result<Self, BundleNameError> {
        let name = name.as_ref();
        if name.is_empty() {
            return Err(BundleNameError::Empty);
        }
        if name.contains('/') || name.contains('\\') {
            return Err(BundleNameError::Path {
                name: assets::AssetName::new(name),
            });
        }
        VfsPath::new(format!("/{name}")).map_err(|source| BundleNameError::Invalid {
            name: name.to_owned(),
            source,
        })?;
        Ok(Self(name.to_owned()))
    }

    /// Returns the text of the Bundle Name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for BundleName {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl PartialEq<str> for BundleName {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

/// A reason a text is not an asset bundle name.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BundleNameError {
    /// The name is empty.
    #[error("the Bundle Name is empty")]
    Empty,
    /// The name holds a path separator.
    #[error(
        "the Bundle Name {name} holds a path separator, and a Bundle Name is an asset bundle name and not a path"
    )]
    Path {
        /// The name that holds the separator.
        name: assets::AssetName,
    },
    /// The name holds a byte or a component that an asset bundle name cannot
    /// carry.
    #[error("the Bundle Name {name} is not an asset bundle name: {source}")]
    Invalid {
        /// The name that does not hold.
        name: String,
        /// The reason a virtual path component rejects the name.
        #[source]
        source: vfs::PathError,
    },
}

/// The declarations that one Asset Script run records, with its Mounts resolved
/// and its Bundles resolved against the Processor Registry.
#[derive(Debug)]
pub struct ScriptPlan {
    bundles: Vec<ScriptBundle>,
    mounts: Vec<Mount>,
}

impl ScriptPlan {
    /// Returns the Bundles that the script declares, in Bundle Name order.
    #[must_use]
    pub fn bundles(&self) -> &[ScriptBundle] {
        &self.bundles
    }

    /// Returns the Bundle that the script declares under the Bundle Name
    /// `name`, when it declares one.
    #[must_use]
    pub fn bundle(&self, name: &str) -> Option<&ScriptBundle> {
        self.bundles
            .iter()
            .find(|bundle| bundle.name.as_str() == name)
    }

    /// Returns the Mounts that the script declares, in declaration order.
    #[must_use]
    pub fn mounts(&self) -> &[Mount] {
        &self.mounts
    }

    /// Returns the Bundles that the script declares.
    pub(crate) fn into_bundles(self) -> Vec<ScriptBundle> {
        self.bundles
    }
}

/// One Bundle that an Asset Script declares, with its Root Assets resolved.
#[derive(Debug)]
pub struct ScriptBundle {
    name: BundleName,
    roots: Vec<RootAsset>,
}

impl ScriptBundle {
    /// Returns the Bundle Name that the script declares.
    #[must_use]
    pub fn name(&self) -> &BundleName {
        &self.name
    }

    /// Returns the Root Assets in name order.
    #[must_use]
    pub fn roots(&self) -> &[RootAsset] {
        &self.roots
    }

    /// Returns the Bundle Name and the Root Assets that belong to it.
    pub(crate) fn into_parts(self) -> (BundleName, Vec<RootAsset>) {
        (self.name, self.roots)
    }
}

/// Runs the Asset Script at `script`, resolves its Mount declarations through
/// the VFS, and resolves every Root Declaration against `registry`.
///
/// The script runs in a fresh Lua 5.5 state, and its `DEBUG` global equals
/// `debug`, so the script and its Build Scripts choose the Processor Settings
/// that the Cook Mode asks for. The state drops after the script declares its
/// Mounts and Bundles, before the declarations resolve. The Build Scripts are
/// reached through `require` from below the physical project root, and a
/// relative Mount path resolves against that root.
///
/// # Errors
///
/// Returns a [ScriptError] when the script does not read, does not execute,
/// rejects a Mount declaration, declares a Bundle more than once, rejects a Root
/// Declaration, repeats a Root Asset name, gives two Root Assets of one Bundle
/// one Asset Id, or runs over a project root that has no physical directory.
pub fn execute(
    vfs: &Vfs,
    script: &VfsPath,
    registry: &ProcessorRegistry,
    debug: bool,
) -> Result<ScriptPlan, ScriptError> {
    let bytes = vfs.load(script).map_err(|source| ScriptError::Read {
        script: script.clone(),
        source,
    })?;
    let text = String::from_utf8(bytes.to_vec()).map_err(|source| ScriptError::Text {
        script: script.clone(),
        source,
    })?;
    let root_path = VfsPath::new("/").expect("the root is a virtual path");
    let root = vfs
        .directory(&root_path)
        .ok_or_else(|| ScriptError::ProjectRoot {
            script: script.clone(),
        })?;

    let declared = declare(script, &text, registry, debug, &root)?;
    let mounts = resolve_mounts(script, declared.mounts, &root)?;
    let bundles = resolve(script, registry, declared.bundles)?;
    Ok(ScriptPlan { bundles, mounts })
}

/// One Mount declaration as the script records it, before resolution.
struct RawMount {
    point: String,
    path: String,
}

/// The Mounts and Bundles that one script execution records, before resolution.
struct RawScript {
    mounts: Vec<RawMount>,
    bundles: Vec<RawBundle>,
}

/// One Bundle as the script records it, before resolution.
struct RawBundle {
    name: BundleName,
    roots: BTreeMap<String, RawRoot>,
}

/// One Root Declaration as the script records it, before resolution.
struct RawRoot {
    source: String,
    cook: String,
    settings: BTreeMap<String, SettingValue>,
}

/// Executes the script and returns the Mounts and Bundles that its `mount` and
/// `build` calls record.
fn declare(
    script: &VfsPath,
    text: &str,
    registry: &ProcessorRegistry,
    debug: bool,
    root: &Path,
) -> Result<RawScript, ScriptError> {
    let lua = Lua::new();
    let builds: Rc<RefCell<Vec<RawBundle>>> = Rc::new(RefCell::new(Vec::new()));
    let mounts: Rc<RefCell<Vec<RawMount>>> = Rc::new(RefCell::new(Vec::new()));
    let rejected: Rc<RefCell<Option<ScriptError>>> = Rc::new(RefCell::new(None));

    let execution_error = |source: mlua::Error| ScriptError::Execute {
        script: script.to_owned(),
        source,
    };

    let globals = lua.globals();
    let cook = lua.create_table().map_err(execution_error)?;
    for entry in registry.entries() {
        cook.set(entry.name(), entry.name())
            .map_err(execution_error)?;
    }
    globals.set("Cook", cook).map_err(execution_error)?;
    globals.set("DEBUG", debug).map_err(execution_error)?;

    let mount = {
        let mounts = Rc::clone(&mounts);
        let rejected = Rc::clone(&rejected);
        let path = script.to_owned();
        lua.create_function(move |_, (point, target): (Value, Value)| {
            match extract_mount(&path, point, target) {
                Ok(declared) => {
                    mounts.borrow_mut().push(declared);
                    Ok(())
                }
                Err(error) => {
                    let message = error.to_string();
                    if rejected.borrow().is_none() {
                        *rejected.borrow_mut() = Some(error);
                    }
                    Err(mlua::Error::runtime(message))
                }
            }
        })
        .map_err(execution_error)?
    };
    globals.set("mount", mount).map_err(execution_error)?;

    let build = {
        let builds = Rc::clone(&builds);
        let rejected = Rc::clone(&rejected);
        let path = script.to_owned();
        lua.create_function(move |_, (name, map): (Value, Value)| {
            match extract_bundle(&path, name, map) {
                Ok(bundle) => {
                    builds.borrow_mut().push(bundle);
                    Ok(())
                }
                Err(error) => {
                    let message = error.to_string();
                    if rejected.borrow().is_none() {
                        *rejected.borrow_mut() = Some(error);
                    }
                    Err(mlua::Error::runtime(message))
                }
            }
        })
        .map_err(execution_error)?
    };
    globals.set("build", build).map_err(execution_error)?;

    let package: Table = globals.get("package").map_err(execution_error)?;
    let current: String = package.get("path").map_err(execution_error)?;
    let root_text = root.to_string_lossy();
    let root_text = root_text
        .strip_prefix(r"\\?\")
        .unwrap_or(&root_text)
        .replace('\\', "/");
    let entries =
        format!("{root_text}/{BUILD_SCRIPTS}/?.lua;{root_text}/{BUILD_SCRIPTS}/?/init.lua");
    let path = if current.is_empty() {
        entries
    } else {
        format!("{current};{entries}")
    };
    package.set("path", path).map_err(execution_error)?;

    let outcome = lua
        .load(text)
        .set_name(format!("@{}", script.as_str()))
        .exec();
    drop(lua);

    if let Some(error) = rejected.borrow_mut().take() {
        return Err(error);
    }
    match outcome {
        Ok(()) => Ok(RawScript {
            mounts: mounts.borrow_mut().split_off(0),
            bundles: builds.borrow_mut().split_off(0),
        }),
        Err(source) => Err(ScriptError::Execute {
            script: script.to_owned(),
            source,
        }),
    }
}

/// Extracts one Mount declaration from the arguments of one `mount` call.
fn extract_mount(script: &VfsPath, point: Value, path: Value) -> Result<RawMount, ScriptError> {
    let point = match point {
        Value::String(text) => text.to_string_lossy(),
        other => {
            return Err(ScriptError::MountArgument {
                script: script.to_owned(),
                argument: "point",
                found: other.type_name(),
            });
        }
    };
    let path = match path {
        Value::String(text) => text.to_string_lossy(),
        other => {
            return Err(ScriptError::MountArgument {
                script: script.to_owned(),
                argument: "path",
                found: other.type_name(),
            });
        }
    };
    Ok(RawMount { point, path })
}

/// Resolves the Mount declarations that the script recorded through the VFS.
///
/// A relative path resolves against the physical project root `root`.
fn resolve_mounts(
    script: &VfsPath,
    declared: Vec<RawMount>,
    root: &Path,
) -> Result<Vec<Mount>, ScriptError> {
    let mut mounts = Vec::with_capacity(declared.len());
    for raw in declared {
        let RawMount { point, path } = raw;
        let candidate = Path::new(&path);
        let target = if candidate.is_absolute() {
            candidate.to_path_buf()
        } else {
            root.join(candidate)
        };
        let mount = Mount::dir(&point, &target).map_err(|source| ScriptError::MountRejected {
            script: script.to_owned(),
            point,
            path,
            source,
        })?;
        mounts.push(mount);
    }
    Ok(mounts)
}

/// Extracts one Bundle from the arguments of one `build` call.
fn extract_bundle(script: &VfsPath, name: Value, map: Value) -> Result<RawBundle, ScriptError> {
    let name = match name {
        Value::String(text) => {
            let text = text.to_string_lossy();
            BundleName::new(&text).map_err(|source| ScriptError::BundleName {
                script: script.to_owned(),
                name: text,
                source,
            })?
        }
        other => {
            return Err(ScriptError::BundleNameType {
                script: script.to_owned(),
                found: other.type_name(),
            });
        }
    };
    let map = match map {
        Value::Table(table) => table,
        other => {
            return Err(ScriptError::Declaration {
                script: script.to_owned(),
                bundle: name.as_str().to_owned(),
                source: Box::new(DeclarationError::BuildMapType {
                    found: other.type_name(),
                }),
            });
        }
    };

    let declaration = |source| ScriptError::Declaration {
        script: script.to_owned(),
        bundle: name.as_str().to_owned(),
        source: Box::new(source),
    };
    let mut roots = BTreeMap::new();
    for pair in map.pairs::<Value, Value>() {
        let (key, value) = pair.map_err(|source| {
            declaration(DeclarationError::Table {
                table: "Build Map",
                source,
            })
        })?;
        let root = match key {
            Value::String(text) => text.to_string_lossy(),
            other => {
                return Err(declaration(DeclarationError::RootNameType {
                    found: other.type_name(),
                }));
            }
        };
        let table = match value {
            Value::Table(table) => table,
            other => {
                return Err(declaration(DeclarationError::RootNotTable {
                    root,
                    found: other.type_name(),
                }));
            }
        };
        let extracted = extract_declaration(&root, table).map_err(declaration)?;
        roots.insert(root, extracted);
    }

    Ok(RawBundle { name, roots })
}

/// Extracts one flat Root Declaration from its table.
fn extract_declaration(root: &str, table: Table) -> Result<RawRoot, DeclarationError> {
    let mut source = None;
    let mut cook = None;
    let mut settings = BTreeMap::new();

    for pair in table.pairs::<Value, Value>() {
        let (key, value) = pair.map_err(|source| DeclarationError::Table {
            table: "Root Declaration",
            source,
        })?;
        let key = match key {
            Value::String(text) => text.to_string_lossy(),
            other => {
                return Err(DeclarationError::FieldKeyType {
                    root: root.to_owned(),
                    found: other.type_name(),
                });
            }
        };
        match key.as_str() {
            "source" => {
                let Value::String(text) = value else {
                    return Err(DeclarationError::FieldType {
                        root: root.to_owned(),
                        field: "source",
                        found: value.type_name(),
                    });
                };
                source = Some(text.to_string_lossy());
            }
            "cook" => {
                let Value::String(text) = value else {
                    return Err(DeclarationError::FieldType {
                        root: root.to_owned(),
                        field: "cook",
                        found: value.type_name(),
                    });
                };
                cook = Some(text.to_string_lossy());
            }
            _ => {
                let value = setting_value(root, &key, value)?;
                settings.insert(key, value);
            }
        }
    }

    let source = source.ok_or_else(|| DeclarationError::MissingField {
        root: root.to_owned(),
        field: "source",
    })?;
    let cook = cook.ok_or_else(|| DeclarationError::MissingField {
        root: root.to_owned(),
        field: "cook",
    })?;
    Ok(RawRoot {
        source,
        cook,
        settings,
    })
}

/// Converts one Lua value beside `source` and `cook` into a Processor Setting
/// value.
fn setting_value(root: &str, field: &str, value: Value) -> Result<SettingValue, DeclarationError> {
    match value {
        Value::Boolean(value) => Ok(SettingValue::Bool(value)),
        Value::Integer(value) => Ok(SettingValue::Integer(value)),
        Value::Number(value) => Ok(SettingValue::Float(value)),
        Value::String(text) => Ok(SettingValue::Text(text.to_string_lossy())),
        Value::Table(table) => {
            let value = setting_table(root, field, table)?;
            Ok(SettingValue::Table(value))
        }
        other => Err(DeclarationError::SettingType {
            root: root.to_owned(),
            field: field.to_owned(),
            found: other.type_name(),
        }),
    }
}

/// Converts a Lua table setting into its map of names to values.
fn setting_table(
    root: &str,
    field: &str,
    table: Table,
) -> Result<BTreeMap<String, Option<String>>, DeclarationError> {
    let mut values = BTreeMap::new();
    for pair in table.pairs::<Value, Value>() {
        let (key, value) = pair.map_err(|source| DeclarationError::Table {
            table: "table setting",
            source,
        })?;
        let name = match key {
            Value::String(text) => text.to_string_lossy(),
            other => {
                return Err(DeclarationError::TableKeyType {
                    root: root.to_owned(),
                    field: field.to_owned(),
                    found: other.type_name(),
                });
            }
        };
        let value = match value {
            Value::String(text) => Some(text.to_string_lossy()),
            Value::Boolean(true) => None,
            other => {
                return Err(DeclarationError::TableValue {
                    root: root.to_owned(),
                    field: field.to_owned(),
                    name,
                    found: other.type_name(),
                });
            }
        };
        values.insert(name, value);
    }
    Ok(values)
}

/// Resolves the declarations that the script recorded against `registry`.
fn resolve(
    script: &VfsPath,
    registry: &ProcessorRegistry,
    mut declared: Vec<RawBundle>,
) -> Result<Vec<ScriptBundle>, ScriptError> {
    declared.sort_by(|left, right| left.name.cmp(&right.name));

    let mut bundles = Vec::with_capacity(declared.len());
    let mut names = BTreeMap::new();
    for bundle in declared {
        if names.insert(bundle.name.clone(), ()).is_some() {
            return Err(ScriptError::RepeatedBundle {
                script: script.to_owned(),
                name: bundle.name,
            });
        }
        let declaration = |source| ScriptError::Declaration {
            script: script.to_owned(),
            bundle: bundle.name.as_str().to_owned(),
            source: Box::new(source),
        };
        let mut roots = Vec::with_capacity(bundle.roots.len());
        for (root_name, raw) in bundle.roots {
            let source = VfsPath::new(&raw.source).map_err(|source| {
                declaration(DeclarationError::SourcePath {
                    root: root_name.clone(),
                    source_text: raw.source,
                    source,
                })
            })?;
            let entry = registry.get(&raw.cook).ok_or_else(|| {
                declaration(DeclarationError::UnknownProcessor {
                    root: root_name.clone(),
                    name: raw.cook,
                })
            })?;
            let settings = entry.settings(raw.settings).map_err(|source| {
                declaration(DeclarationError::Settings {
                    root: root_name.clone(),
                    source,
                })
            })?;
            let processor = entry.construct(settings.clone());
            roots.push(RootAsset::new(
                root_name,
                source,
                processor,
                settings,
                script.to_owned(),
            ));
        }
        bundles.push(ScriptBundle {
            name: bundle.name,
            roots,
        });
    }

    let mut root_names: BTreeMap<String, String> = BTreeMap::new();
    for bundle in &bundles {
        for root in bundle.roots() {
            if let Some(first) =
                root_names.insert(root.name().to_owned(), bundle.name.as_str().to_owned())
            {
                return Err(ScriptError::RepeatedRoot {
                    script: script.to_owned(),
                    name: root.name().to_owned(),
                    first,
                    second: bundle.name.as_str().to_owned(),
                });
            }
        }
        let mut ids: BTreeMap<AssetId, String> = BTreeMap::new();
        for root in bundle.roots() {
            if let Some(first) = ids.insert(root.id(), root.name().to_owned()) {
                return Err(ScriptError::RepeatedAssetId {
                    script: script.to_owned(),
                    bundle: bundle.name.as_str().to_owned(),
                    id: root.id(),
                    first,
                    second: root.name().to_owned(),
                });
            }
        }
    }

    Ok(bundles)
}

/// A reason a declaration that an Asset Script records does not hold.
#[derive(Debug, Error)]
pub enum DeclarationError {
    /// The second argument of `build` is not a table.
    #[error("the Build Map holds {found}, not a table")]
    BuildMapType {
        /// The type of the value that the script gave.
        found: &'static str,
    },
    /// A table of the declaration does not list.
    #[error("the {table} table does not list: {source}")]
    Table {
        /// The table that does not list.
        table: &'static str,
        /// The reason the table does not list.
        #[source]
        source: mlua::Error,
    },
    /// A key of the Build Map is not a Root Asset name.
    #[error("the Build Map holds a key of type {found}, not a Root Asset name")]
    RootNameType {
        /// The type of the key that the script gave.
        found: &'static str,
    },
    /// A value of the Build Map is not a Root Declaration table.
    #[error("the Build Map maps the Root Asset {root} to {found}, not a table")]
    RootNotTable {
        /// The Root Asset name.
        root: String,
        /// The type of the value that the script gave.
        found: &'static str,
    },
    /// A key of a Root Declaration is not a field name.
    #[error("the Root Declaration of {root} holds a field key of type {found}, not a name")]
    FieldKeyType {
        /// The Root Asset name.
        root: String,
        /// The type of the key that the script gave.
        found: &'static str,
    },
    /// The `source` or `cook` field does not hold a name.
    #[error("the field {field} of the Root Declaration of {root} holds {found}, not a name")]
    FieldType {
        /// The Root Asset name.
        root: String,
        /// The reserved field.
        field: &'static str,
        /// The type of the value that the script gave.
        found: &'static str,
    },
    /// The Root Declaration states neither `source` nor `cook`.
    #[error("the Root Declaration of {root} states no {field}")]
    MissingField {
        /// The Root Asset name.
        root: String,
        /// The reserved field that the declaration omits.
        field: &'static str,
    },
    /// A Processor Setting holds a Lua value of an unsupported kind.
    #[error(
        "the field {field} of the Root Declaration of {root} holds {found}, not a Processor Setting value"
    )]
    SettingType {
        /// The Root Asset name.
        root: String,
        /// The setting key.
        field: String,
        /// The type of the value that the script gave.
        found: &'static str,
    },
    /// A table setting holds a key that is not a name.
    #[error(
        "the table setting {field} of the Root Declaration of {root} holds a key of type {found}, not a name"
    )]
    TableKeyType {
        /// The Root Asset name.
        root: String,
        /// The setting key.
        field: String,
        /// The type of the key that the script gave.
        found: &'static str,
    },
    /// A table setting maps a name to a value that is not a name or true.
    #[error(
        "the table setting {field} of the Root Declaration of {root} maps {name} to {found}, and a table maps a name to a name or true"
    )]
    TableValue {
        /// The Root Asset name.
        root: String,
        /// The setting key.
        field: String,
        /// The name that the table maps.
        name: String,
        /// The type of the value that the script gave.
        found: &'static str,
    },
    /// The source of a Root Declaration does not name a virtual path.
    #[error(
        "the source {source_text} of the Root Declaration of {root} does not name a virtual path: {source}"
    )]
    SourcePath {
        /// The Root Asset name.
        root: String,
        /// The source as the script wrote it.
        source_text: String,
        /// The reason the path does not hold.
        #[source]
        source: vfs::PathError,
    },
    /// The cook value of a Root Declaration names no processor.
    #[error(
        "the cook value {name} of the Root Declaration of {root} names no processor of the Processor Registry"
    )]
    UnknownProcessor {
        /// The Root Asset name.
        root: String,
        /// The processor name that the script gave.
        name: String,
    },
    /// The Processor Settings of a Root Declaration do not hold.
    #[error("the Processor Settings of the Root Declaration of {root} do not hold: {source}")]
    Settings {
        /// The Root Asset name.
        root: String,
        /// The reason the settings do not hold.
        #[source]
        source: SettingsError,
    },
}

/// A reason the Asset Script does not declare the Bundles of the project.
#[derive(Debug, Error)]
pub enum ScriptError {
    /// The script file does not read.
    #[error("the Asset Script {script} does not read: {source}")]
    Read {
        /// The Asset Script.
        script: VfsPath,
        /// The reason the read failed.
        #[source]
        source: io::Error,
    },
    /// The script file is not UTF-8 text.
    #[error("the Asset Script {script} is not UTF-8 text: {source}")]
    Text {
        /// The Asset Script.
        script: VfsPath,
        /// The reason the bytes are not text.
        #[source]
        source: FromUtf8Error,
    },
    /// The script does not execute.
    #[error("the Asset Script {script} does not execute: {source}")]
    Execute {
        /// The Asset Script.
        script: VfsPath,
        /// The reason the script does not execute.
        #[source]
        source: mlua::Error,
    },
    /// The project root does not back the virtual root.
    #[error("the project root of the Asset Script {script} is not a physical directory")]
    ProjectRoot {
        /// The Asset Script.
        script: VfsPath,
    },
    /// A `mount` call gives a point or a path that is not a name.
    #[error(
        "the mount call of the Asset Script {script} gives a {argument} of type {found}, not a name"
    )]
    MountArgument {
        /// The Asset Script.
        script: VfsPath,
        /// The argument that is not a name.
        argument: &'static str,
        /// The type of the value that the script gave.
        found: &'static str,
    },
    /// A Mount declaration does not hold in the VFS.
    #[error("the mount of {path} at {point} of the Asset Script {script} does not hold: {source}")]
    MountRejected {
        /// The Asset Script.
        script: VfsPath,
        /// The mount point that the script named.
        point: String,
        /// The real directory path that the script named.
        path: String,
        /// The reason the VFS rejects the Mount.
        #[source]
        source: io::Error,
    },
    /// A `build` call gives a Bundle Name that is not a name.
    #[error(
        "the build call of the Asset Script {script} gives a Bundle Name of type {found}, not a name"
    )]
    BundleNameType {
        /// The Asset Script.
        script: VfsPath,
        /// The type of the value that the script gave.
        found: &'static str,
    },
    /// A `build` call gives a name that is not an asset bundle name.
    #[error("the build call of the Asset Script {script} rejects the name {name}: {source}")]
    BundleName {
        /// The Asset Script.
        script: VfsPath,
        /// The name that the script gave.
        name: String,
        /// The reason the name is not an asset bundle name.
        #[source]
        source: BundleNameError,
    },
    /// A Bundle of the script holds a Root Declaration that does not hold.
    #[error("the Asset Script {script} rejects a declaration of the Bundle {bundle}: {source}")]
    Declaration {
        /// The Asset Script.
        script: VfsPath,
        /// The Bundle Name that the declaration belongs to.
        bundle: String,
        /// The reason the declaration does not hold.
        #[source]
        source: Box<DeclarationError>,
    },
    /// The script declares one Bundle Name more than once.
    #[error("the Asset Script {script} declares the Bundle {name} more than once")]
    RepeatedBundle {
        /// The Asset Script.
        script: VfsPath,
        /// The Bundle Name that repeats.
        name: BundleName,
    },
    /// The script declares one Root Asset name in more than one place.
    #[error(
        "the Asset Script {script} declares the Root Asset {name} in the Bundles {first} and {second}, and a Root Asset name is unique across the project"
    )]
    RepeatedRoot {
        /// The Asset Script.
        script: VfsPath,
        /// The Root Asset name that repeats.
        name: String,
        /// The first Bundle that declares the name.
        first: String,
        /// The second Bundle that declares the name.
        second: String,
    },
    /// One Bundle declares two Root Assets of one Asset Id.
    #[error(
        "the Asset Script {script} gives the Bundle {bundle} the Root Assets {first} and {second} the same Asset Id {id}"
    )]
    RepeatedAssetId {
        /// The Asset Script.
        script: VfsPath,
        /// The Bundle Name.
        bundle: String,
        /// The Asset Id that both Root Assets give.
        id: AssetId,
        /// The first Root Asset name.
        first: String,
        /// The second Root Asset name.
        second: String,
    },
}
