// SPDX-License-Identifier: GPL-3.0-or-later

//! The declarations that one Asset Script run records, before resolution, and their resolution against the VFS and the Processor Registry.

use std::{collections::BTreeMap, path::Path};

use assets::AssetId;
use mlua::{Table, Value};
use vfs::{Mount, VfsPath};

use crate::{
    bundle::RootAsset,
    processor::{ProcessorRegistry, SettingValue},
};

use super::{
    BundleName, DeclarationError, RepeatedAssetIds, RepeatedRootNames, ScriptBundle, ScriptError,
};

/// One Mount declaration as the script records it, before resolution.
pub(super) struct RawMount {
    point: String,
    path: String,
}

/// The Mounts and Bundles that one script execution records, before resolution.
pub(super) struct RawScript {
    pub(super) mounts: Vec<RawMount>,
    pub(super) bundles: Vec<RawBundle>,
}

/// One Bundle as the script records it, before resolution.
pub(super) struct RawBundle {
    name: BundleName,
    roots: BTreeMap<String, RawRoot>,
}

/// One Root Declaration as the script records it, before resolution.
struct RawRoot {
    source: String,
    cook: String,
    settings: BTreeMap<String, SettingValue>,
}

/// Extracts one Mount declaration from the arguments of one `mount` call.
pub(super) fn extract_mount(
    script: &VfsPath,
    point: Value,
    path: Value,
) -> Result<RawMount, ScriptError> {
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
pub(super) fn resolve_mounts(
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
pub(super) fn extract_bundle(
    script: &VfsPath,
    name: Value,
    map: Value,
) -> Result<RawBundle, ScriptError> {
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
                source: Box::new(source),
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
            source: Box::new(source),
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
            source: Box::new(source),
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
pub(super) fn resolve(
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
            roots.push(RootAsset::new(root_name, source, processor, settings));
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
                    repeated: Box::new(RepeatedRootNames {
                        name: root.name().to_owned(),
                        first,
                        second: bundle.name.as_str().to_owned(),
                    }),
                });
            }
        }
        let mut ids: BTreeMap<AssetId, String> = BTreeMap::new();
        for root in bundle.roots() {
            if let Some(first) = ids.insert(root.id(), root.name().to_owned()) {
                return Err(ScriptError::RepeatedAssetId {
                    script: script.to_owned(),
                    repeated: Box::new(RepeatedAssetIds {
                        bundle: bundle.name.as_str().to_owned(),
                        id: root.id(),
                        first,
                        second: root.name().to_owned(),
                    }),
                });
            }
        }
    }

    Ok(bundles)
}
