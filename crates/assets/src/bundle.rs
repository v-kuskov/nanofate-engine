// SPDX-License-Identifier: GPL-3.0-or-later

//! The Bundle as a caller holds it: one value that answers by name, by Asset Ref
//! and with its Members, for a Bundle and for a Debug Bundle, and that a caller
//! opens through the VFS.

use std::{collections::BTreeMap, error::Error, fmt, io};

use bytes::Bytes;
use uuid::Uuid;
use vfs::{Vfs, VfsPath};

use crate::debug::{self, HEADER_LEN, HeaderError};
use crate::file::{AssetFile, DecodeError, EXTENSION, Member, OpenError};
use crate::{Asset, AssetId, AssetRef};

/// A Bundle that the VFS gave to a caller.
///
/// The value owns the bytes of the file, or the bytes of every file of a Debug
/// Bundle, so it holds no view into them and it reads their tables and headers
/// again on every call. `Bundle::open` accepted those bytes once, so every answer
/// comes from a form that opened.
#[derive(Clone)]
pub struct Bundle {
    /// The form that the caller opened.
    form: Form,
}

/// One of the two forms that a cook writes for one Bundle Config.
#[derive(Clone)]
enum Form {
    /// The Bundle file, which the value owns.
    File(Bytes),
    /// The Debug Bundle that lies beside that file.
    Debug(DebugForm),
}

/// A Debug Bundle, as the VFS gave it.
#[derive(Clone)]
struct DebugForm {
    /// Every Debug Mode Asset of the directory, ascending by Asset Id.
    members: BTreeMap<AssetId, DebugMember>,
    /// The Asset Id that every name of the Name Index reaches.
    names: BTreeMap<String, AssetId>,
}

/// One Debug Mode Asset of a Debug Bundle: the header of its file, and the
/// payload that follows the header.
#[derive(Clone)]
struct DebugMember {
    /// The Asset Type Id that the header names.
    asset_type: Uuid,
    /// The payload version that the header names.
    version: u32,
    /// The name that reaches the Member, or `None` when no name reaches it.
    name: Option<String>,
    /// The payload, as the processor wrote it.
    payload: Bytes,
}

impl Bundle {
    /// Opens the form of the Bundle that `path` names in `vfs`.
    ///
    /// The path is the one that a cook wrote for a Bundle Config, so a caller
    /// that holds the config holds the path of its Bundle. The Debug Bundle of
    /// that config lies at the same path without the extension, and the reader
    /// serves it in place of the file when it holds one, so a caller never asks
    /// which Cook Mode ran.
    ///
    /// # Errors
    ///
    /// Returns `BundleError::Read` when the VFS gives no bytes for `path` or for
    /// a file of the Debug Bundle that lies beside it, `BundleError::Open` when
    /// the bytes are not the file that the writer produces, and
    /// `BundleError::IndexText`, `BundleError::IndexToml`,
    /// `BundleError::IndexId` or `BundleError::Asset` when the Debug Bundle that
    /// it finds does not hold what a cook writes.
    pub fn open(vfs: &Vfs, path: &VfsPath) -> Result<Self, BundleError> {
        if let Some(directory) = debug_path(path)
            && let Some(form) = DebugForm::open(vfs, &directory)?
        {
            return Ok(Self {
                form: Form::Debug(form),
            });
        }

        let bytes = vfs.load(path).map_err(|source| BundleError::Read {
            path: path.clone(),
            source,
        })?;
        AssetFile::open(&bytes).map_err(BundleError::Open)?;
        Ok(Self {
            form: Form::File(bytes),
        })
    }

    /// Returns the Asset Ref of the Member that `name` reaches, or `None` when
    /// the form holds no such name.
    ///
    /// The ref carries the Asset Type Id and the Asset Id that the form records
    /// for that Member, so a caller names no asset type to ask for a name, and
    /// `Bundle::load` decodes the payload that the name holds. The lookup decodes
    /// no payload.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<AssetRef> {
        match &self.form {
            Form::File(bytes) => file(bytes).find(name),
            Form::Debug(debug) => debug.get(name),
        }
    }

    /// Decodes the Member that `reference` names as the asset type `A`.
    ///
    /// # Errors
    ///
    /// Returns a `DecodeError` when the Asset Type Id of `reference` differs from
    /// the one of `A`, when the form holds no Member with the Asset Id of the
    /// ref, when that Member holds another type than the ref or another version
    /// of it, or when its payload does not decode as `A`.
    pub fn load<A: Asset>(&self, reference: AssetRef) -> Result<A, DecodeError> {
        match &self.form {
            Form::File(bytes) => file(bytes).load(reference),
            Form::Debug(debug) => debug.load(reference),
        }
    }

    /// Gives every Member that the form holds, ascending by Asset Id, and
    /// decodes no payload.
    #[must_use]
    pub fn members(&self) -> Vec<BundleMember> {
        match &self.form {
            Form::File(bytes) => file(bytes).members().map(BundleMember::of).collect(),
            Form::Debug(debug) => debug.members(),
        }
    }
}

impl fmt::Debug for Bundle {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.form {
            Form::File(bytes) => formatter
                .debug_struct("Bundle")
                .field("bytes", &bytes.len())
                .finish(),
            Form::Debug(debug) => formatter
                .debug_struct("Bundle")
                .field("members", &debug.members.len())
                .finish(),
        }
    }
}

impl DebugForm {
    /// Opens the Debug Bundle at `directory`, or returns `None` when the
    /// directory holds none.
    ///
    /// The Name Index decides whether a Debug Bundle lies there. A cook writes
    /// it after every Debug Mode Asset of the bundle, so a directory that holds
    /// no Name Index holds no Debug Bundle that a reader serves.
    ///
    /// # Errors
    ///
    /// Returns the reason that a Debug Bundle that lies there does not open.
    fn open(vfs: &Vfs, directory: &VfsPath) -> Result<Option<Self>, BundleError> {
        let index_path = debug::index_path(directory).map_err(|source| BundleError::Path {
            path: directory.as_str().to_owned(),
            source,
        })?;
        let index = match vfs.load(&index_path) {
            Ok(index) => index,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(source) => {
                return Err(BundleError::Read {
                    path: index_path,
                    source,
                });
            }
        };
        let names = names(&index_path, &index)?;

        let entries = vfs
            .read_dir(directory)
            .map_err(|source| BundleError::Read {
                path: directory.clone(),
                source,
            })?;
        let mut members = BTreeMap::new();
        for entry in entries {
            if entry.is_dir {
                continue;
            }
            // The Name Index and the Bundle Record lie beside the Debug Mode
            // Assets, and neither is named by an Asset Id.
            let Some(id) = AssetId::from_hex(&entry.name) else {
                continue;
            };
            let path =
                debug::entry(directory, &entry.name).map_err(|source| BundleError::Path {
                    path: directory.as_str().to_owned(),
                    source,
                })?;
            let bytes = vfs.load(&path).map_err(|source| BundleError::Read {
                path: path.clone(),
                source,
            })?;
            let (asset_type, version) =
                debug::header(&bytes).map_err(|reason| BundleError::Asset {
                    path: path.clone(),
                    reason,
                })?;
            members.insert(
                id,
                DebugMember {
                    asset_type,
                    version,
                    name: None,
                    payload: bytes.slice(HEADER_LEN..),
                },
            );
        }

        for (name, id) in &names {
            if let Some(member) = members.get_mut(id) {
                member.name = Some(name.clone());
            }
        }

        Ok(Some(Self { members, names }))
    }

    /// Returns the Asset Ref of the Member that `name` reaches, or `None` when
    /// the Name Index gives no Member of that name.
    ///
    /// The header of a Debug Mode Asset names the type of its Member, so a name
    /// that the Name Index gives and that no Debug Mode Asset holds reaches
    /// nothing.
    fn get(&self, name: &str) -> Option<AssetRef> {
        let id = *self.names.get(name)?;
        let member = self.members.get(&id)?;
        Some(AssetRef::recorded(member.asset_type, id))
    }

    /// Decodes the payload of the Member that `reference` names as the asset type
    /// `A`, after the header of its file agrees with the ref and with `A`.
    fn load<A: Asset>(&self, reference: AssetRef) -> Result<A, DecodeError> {
        if reference.asset_type() != A::TYPE {
            return Err(DecodeError::RefType {
                expected: A::TYPE,
                found: reference.asset_type(),
            });
        }
        let member = self
            .members
            .get(&reference.id())
            .ok_or(DecodeError::Id { id: reference.id() })?;
        if member.asset_type != reference.asset_type() {
            return Err(DecodeError::RefEntry {
                reference: reference.asset_type(),
                entry: member.asset_type,
            });
        }
        if member.version != A::VERSION {
            return Err(DecodeError::RefVersion {
                expected: A::VERSION,
                found: member.version,
            });
        }

        A::read_from_buffer_copying_data(&member.payload).map_err(DecodeError::Payload)
    }

    /// Returns the row of every Member, ascending by Asset Id.
    fn members(&self) -> Vec<BundleMember> {
        self.members
            .iter()
            .map(|(id, member)| BundleMember {
                id: *id,
                asset_type: member.asset_type,
                version: member.version,
                name: member.name.clone(),
            })
            .collect()
    }
}

/// Returns the path of the Debug Bundle that lies beside the Bundle at `path`, or
/// `None` when `path` names no Bundle file.
fn debug_path(path: &VfsPath) -> Option<VfsPath> {
    let text = path.as_str().strip_suffix(EXTENSION)?.strip_suffix('.')?;
    VfsPath::new(text).ok()
}

/// Returns the Asset Id that every name of the Name Index at `path` reaches.
///
/// # Errors
///
/// Returns `BundleError::IndexText` when the bytes are not text,
/// `BundleError::IndexToml` when they are not the TOML that the writer writes,
/// and `BundleError::IndexId` when a row gives a name no Asset Id of 32 lowercase
/// hex characters.
fn names(path: &VfsPath, bytes: &[u8]) -> Result<BTreeMap<String, AssetId>, BundleError> {
    let text =
        std::str::from_utf8(bytes).map_err(|_| BundleError::IndexText { path: path.clone() })?;
    let table: toml::Table = toml::from_str(text).map_err(|source| BundleError::IndexToml {
        path: path.clone(),
        source,
    })?;

    let mut names = BTreeMap::new();
    for (row, (name, value)) in table.iter().enumerate() {
        let id = value
            .as_str()
            .and_then(AssetId::from_hex)
            .ok_or(BundleError::IndexId {
                path: path.clone(),
                row: row + 1,
            })?;
        names.insert(name.clone(), id);
    }
    Ok(names)
}

/// The file that `bytes` hold, which `Bundle::open` accepted.
///
/// The bytes of the value do not change, so a parse that a call repeats cannot
/// fail.
fn file(bytes: &Bytes) -> AssetFile<'_> {
    AssetFile::open(bytes).expect("the bytes opened when the Bundle did")
}

/// One Member of a Bundle, as the reader reports it.
///
/// The row holds what every form of a Bundle records for a Member, so a caller
/// that lists the Members of a Bundle asks no question about its form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleMember {
    /// The Asset Id of the Member.
    id: AssetId,
    /// The Asset Type Id that the Member carries.
    asset_type: Uuid,
    /// Layout version of the payload that the Member holds.
    version: u32,
    /// The name that reaches the Member, or `None` when no name reaches it.
    name: Option<String>,
}

impl BundleMember {
    /// Returns the Asset Id of the Member.
    #[must_use]
    pub fn id(&self) -> AssetId {
        self.id
    }

    /// Returns the Asset Type Id that the Member carries.
    #[must_use]
    pub fn asset_type(&self) -> Uuid {
        self.asset_type
    }

    /// Returns the layout version of the payload that the Member holds.
    #[must_use]
    pub fn version(&self) -> u32 {
        self.version
    }

    /// Returns the name that reaches the Member, or `None` when no name reaches
    /// it.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Returns the row of `member`.
    fn of(member: Member<'_>) -> Self {
        Self {
            id: member.id(),
            asset_type: member.asset_type(),
            version: member.type_version(),
            name: member.name().map(str::to_owned),
        }
    }
}

/// Why the VFS gave no Bundle.
#[derive(Debug)]
pub enum BundleError {
    /// The VFS gave no bytes of the file that the path names.
    Read {
        /// The path that the VFS gave no bytes for.
        path: VfsPath,
        /// The reason that the VFS gave no bytes.
        source: io::Error,
    },
    /// The bytes are not the file that the writer produces.
    Open(OpenError),
    /// A path inside the Debug Bundle does not name a virtual path.
    Path {
        /// The path that does not hold.
        path: String,
        /// The reason that the path does not hold.
        source: vfs::PathError,
    },
    /// The Name Index of the Debug Bundle is not text.
    IndexText {
        /// The path of the Name Index.
        path: VfsPath,
    },
    /// The Name Index of the Debug Bundle is not the TOML that the writer
    /// writes.
    IndexToml {
        /// The path of the Name Index.
        path: VfsPath,
        /// The reason that the bytes are not that TOML.
        source: toml::de::Error,
    },
    /// A row of the Name Index gives a name no Asset Id of 32 lowercase hex
    /// characters.
    IndexId {
        /// The path of the Name Index.
        path: VfsPath,
        /// The row of the Name Index, counted from 1.
        row: usize,
    },
    /// A file of the Debug Bundle is not a Debug Mode Asset.
    Asset {
        /// The path of the file.
        path: VfsPath,
        /// The reason that the bytes hold no header of a Debug Mode Asset.
        reason: HeaderError,
    },
}

impl fmt::Display for BundleError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { path, source } => write!(formatter, "{path} does not read: {source}"),
            Self::Open(error) => write!(formatter, "the file is not a Bundle: {error}"),
            Self::Path { path, source } => {
                write!(formatter, "{path} does not name a virtual path: {source}")
            }
            Self::IndexText { path } => write!(formatter, "the Name Index {path} is not text"),
            Self::IndexToml { path, source } => {
                write!(formatter, "the Name Index {path} is not TOML: {source}")
            }
            Self::IndexId { path, row } => write!(
                formatter,
                "row {row} of the Name Index {path} gives a name no Asset Id of 32 lowercase hex characters"
            ),
            Self::Asset { path, reason } => {
                write!(
                    formatter,
                    "the file {path} is not a Debug Mode Asset: {reason}"
                )
            }
        }
    }
}

impl Error for BundleError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Read { source, .. } => Some(source),
            Self::Open(error) => Some(error),
            Self::Path { source, .. } => Some(source),
            Self::IndexToml { source, .. } => Some(source),
            Self::Asset { reason, .. } => Some(reason),
            Self::IndexText { .. } | Self::IndexId { .. } => None,
        }
    }
}
