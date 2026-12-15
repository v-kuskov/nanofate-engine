// SPDX-License-Identifier: GPL-3.0-or-later

//! Reasons an Asset Script or its declarations do not hold.

use std::{io, string::FromUtf8Error};

use assets::AssetId;
use thiserror::Error;
use vfs::VfsPath;

use crate::processor::SettingsError;

use super::plan::BundleName;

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
        source: Box<mlua::Error>,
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

/// The Root Asset name that repeats across the project, and the two Bundles
/// that declare it.
#[derive(Debug)]
pub struct RepeatedRootNames {
    /// The Root Asset name that repeats.
    pub name: String,
    /// The first Bundle that declares the name.
    pub first: String,
    /// The second Bundle that declares the name.
    pub second: String,
}

/// The Asset Id that two Root Assets of one Bundle give, and the two names.
#[derive(Debug)]
pub struct RepeatedAssetIds {
    /// The Bundle Name.
    pub bundle: String,
    /// The Asset Id that both Root Assets give.
    pub id: AssetId,
    /// The first Root Asset name.
    pub first: String,
    /// The second Root Asset name.
    pub second: String,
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
        source: Box<mlua::Error>,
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
        "the Asset Script {script} declares the Root Asset {} in the Bundles {} and {}, and a Root Asset name is unique across the project",
        .repeated.name,
        .repeated.first,
        .repeated.second
    )]
    RepeatedRoot {
        /// The Asset Script.
        script: VfsPath,
        /// The Root Asset name that repeats and the two Bundles that declare it.
        repeated: Box<RepeatedRootNames>,
    },
    /// One Bundle declares two Root Assets of one Asset Id.
    #[error(
        "the Asset Script {script} gives the Bundle {} the Root Assets {} and {} the same Asset Id {}",
        .repeated.bundle,
        .repeated.first,
        .repeated.second,
        .repeated.id
    )]
    RepeatedAssetId {
        /// The Asset Script.
        script: VfsPath,
        /// The Bundle, the Asset Id and the two Root Asset names that repeat.
        repeated: Box<RepeatedAssetIds>,
    },
}
