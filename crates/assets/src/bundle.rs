// SPDX-License-Identifier: GPL-3.0-or-later

//! The Bundle as a caller holds it: one value that answers by name, by Asset Ref
//! and with its Members, for a Bundle and for a Debug Bundle, and that a caller
//! opens through the VFS.

use std::{collections::BTreeMap, fmt, io};

use bytes::Bytes;
use thiserror::Error;
use uuid::Uuid;
use vfs::{Vfs, VfsPath};

use crate::debug::{self, HEADER_LEN, HeaderError};
use crate::file::{
    AssetFile, BundledAssetInfo, DecodeError, EXTENSION, OpenError, Storage, agrees,
};
use crate::{Asset, AssetId, AssetRef, BlobHash, blob_hash};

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
///
/// A Debug cook writes the Debug Bundle of a config and a Release cook writes
/// its Bundle file, so one config answers two artifacts. A reader names the one
/// that it reads, because a form that lies beside the other never stands in for
/// it by accident.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BundleForm {
    /// The Bundle file, which a Release cook writes.
    File,
    /// The Debug Bundle directory, which a Debug cook writes.
    Debug,
}

impl BundleForm {
    /// Returns the name of the form, as a report prints it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::File => "Bundle file",
            Self::Debug => "Debug Bundle",
        }
    }
}

impl fmt::Display for BundleForm {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

/// The form that the value holds, and what the form gave it.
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
    /// serves it in place of the file when it holds one, so a caller that asks
    /// for no form never fails over the question which Cook Mode ran.
    ///
    /// A caller that must read one form asks for it with [Bundle::open_file] or
    /// [Bundle::open_debug] and names it with [Bundle::form].
    ///
    /// # Errors
    ///
    /// Returns `BundleError::Read` when the VFS gives no bytes for `path` or for
    /// a file of the Debug Bundle that lies beside it, `BundleError::Open` when
    /// the bytes are not the file that the writer produces,
    /// `BundleError::IndexText`, `BundleError::IndexToml`,
    /// `BundleError::IndexId` or `BundleError::Asset` when the Debug Bundle that
    /// it finds does not hold what a cook writes. A path that holds neither form
    /// gives the `BundleError::Read` of the file that lies at neither.
    pub fn open(vfs: &Vfs, path: &VfsPath) -> Result<Self, BundleError> {
        match Self::open_debug(vfs, path) {
            Err(BundleError::Absent { .. }) => Self::open_file(vfs, path),
            form => form,
        }
    }

    /// Opens the Bundle file that `path` names in `vfs`, and never the Debug
    /// Bundle that lies beside it.
    ///
    /// The path is the one that a cook wrote for a Bundle Config, so the file
    /// holds what a Release cook packed for that config.
    ///
    /// # Errors
    ///
    /// Returns `BundleError::Read` when the VFS gives no bytes for `path`, which
    /// is what it answers when no file lies there, and `BundleError::Open` when
    /// the bytes are not the file that the writer produces.
    pub fn open_file(vfs: &Vfs, path: &VfsPath) -> Result<Self, BundleError> {
        let bytes = vfs.load(path).map_err(|source| BundleError::Read {
            path: path.clone(),
            source,
        })?;
        AssetFile::open(&bytes).map_err(BundleError::Open)?;
        Ok(Self {
            form: Form::File(bytes),
        })
    }

    /// Opens the Debug Bundle that lies beside the Bundle file at `path`, and
    /// never that file.
    ///
    /// The path is the one that a cook wrote for a Bundle Config, so the Debug
    /// Bundle of that config lies at the same path without the extension. The
    /// directory holds what a Debug cook packed for that config.
    ///
    /// # Errors
    ///
    /// Returns `BundleError::Absent` when no Name Index lies beside `path`,
    /// `BundleError::Read` when the VFS gives no bytes of a file of the Debug
    /// Bundle, and `BundleError::IndexText`, `BundleError::IndexToml`,
    /// `BundleError::IndexId` or `BundleError::Asset` when the Debug Bundle does
    /// not hold what a cook writes.
    pub fn open_debug(vfs: &Vfs, path: &VfsPath) -> Result<Self, BundleError> {
        let directory = debug_path(path).ok_or_else(|| BundleError::Absent {
            path: path.clone(),
            form: BundleForm::Debug,
        })?;
        let form = DebugForm::open(vfs, &directory)?.ok_or_else(|| BundleError::Absent {
            path: directory.clone(),
            form: BundleForm::Debug,
        })?;
        Ok(Self {
            form: Form::Debug(form),
        })
    }

    /// Returns the form that the value holds.
    #[must_use]
    pub fn form(&self) -> BundleForm {
        match &self.form {
            Form::File(_) => BundleForm::File,
            Form::Debug(_) => BundleForm::Debug,
        }
    }

    /// Returns the hash of the payload of the Member `id`, as its processor
    /// wrote it and before any storage compressed it, or `None` when the form
    /// holds no Member of that Asset Id or its payload does not read.
    ///
    /// The two forms of one Bundle store one payload differently, so this value
    /// tells a Member that the forms agree on from one that they do not.
    #[must_use]
    pub fn payload_hash(&self, id: AssetId) -> Option<BlobHash> {
        match &self.form {
            Form::File(bytes) => file(bytes).payload_hash(id),
            Form::Debug(debug) => Some(blob_hash(&debug.members.get(&id)?.payload)),
        }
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
        let member = self
            .members
            .get(&reference.id())
            .ok_or(DecodeError::Id { id: reference.id() })?;
        agrees::<A>(reference, member.asset_type, member.version)?;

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
                storage: Storage::Stored {
                    size: member.payload.len() as u64,
                },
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
/// and `BundleError::IndexId` when a key gives a name no Asset Id of 32 lowercase
/// hex characters.
fn names(path: &VfsPath, bytes: &[u8]) -> Result<BTreeMap<String, AssetId>, BundleError> {
    let text =
        std::str::from_utf8(bytes).map_err(|_| BundleError::IndexText { path: path.clone() })?;
    let table: toml::Table = toml::from_str(text).map_err(|source| BundleError::IndexToml {
        path: path.clone(),
        source,
    })?;

    let mut names = BTreeMap::new();
    for (key, (name, value)) in table.iter().enumerate() {
        let id = value
            .as_str()
            .and_then(AssetId::from_hex)
            .ok_or(BundleError::IndexId {
                path: path.clone(),
                key: key + 1,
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
    /// How the form stores the payload of the Member.
    storage: Storage,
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

    /// Returns how the form stores the payload of the Member.
    ///
    /// A Debug Mode Asset holds its payload as its processor wrote it, so the
    /// stored size of a Member of a Debug Bundle is the size that it holds
    /// before its storage.
    #[must_use]
    pub fn storage(&self) -> Storage {
        self.storage
    }

    /// Returns the row of `info`.
    fn of(info: BundledAssetInfo<'_>) -> Self {
        Self {
            id: info.id(),
            asset_type: info.asset_type(),
            version: info.type_version(),
            name: info.name().map(str::to_owned),
            storage: info.storage(),
        }
    }
}

/// Why the VFS gave no Bundle.
#[derive(Debug, Error)]
pub enum BundleError {
    /// The VFS gave no bytes of the file that the path names.
    #[error("{path} does not read: {source}")]
    Read {
        /// The path that the VFS gave no bytes for.
        path: VfsPath,
        /// The reason that the VFS gave no bytes.
        #[source]
        source: io::Error,
    },
    /// The form that the caller asked for does not lie at that path.
    #[error("no {form} lies at {path}")]
    Absent {
        /// The path that holds no such form.
        path: VfsPath,
        /// The form that the caller asked for.
        form: BundleForm,
    },
    /// The bytes are not the file that the writer produces.
    #[error("the file is not a Bundle: {0}")]
    Open(#[source] OpenError),
    /// A path inside the Debug Bundle does not name a virtual path.
    #[error("{path} does not name a virtual path: {source}")]
    Path {
        /// The path that does not hold.
        path: String,
        /// The reason that the path does not hold.
        #[source]
        source: vfs::PathError,
    },
    /// The Name Index of the Debug Bundle is not text.
    #[error("the Name Index {path} is not text")]
    IndexText {
        /// The path of the Name Index.
        path: VfsPath,
    },
    /// The Name Index of the Debug Bundle is not the TOML that the writer
    /// writes.
    #[error("the Name Index {path} is not TOML: {source}")]
    IndexToml {
        /// The path of the Name Index.
        path: VfsPath,
        /// The reason that the bytes are not that TOML.
        #[source]
        source: toml::de::Error,
    },
    /// A key of the Name Index gives a name no Asset Id of 32 lowercase hex
    /// characters.
    #[error(
        "key {key} of the Name Index {path} gives a name no Asset Id of 32 lowercase hex characters"
    )]
    IndexId {
        /// The path of the Name Index.
        path: VfsPath,
        /// The position of the key among the keys of the Name Index, counted
        /// from 1.
        key: usize,
    },
    /// A file of the Debug Bundle is not a Debug Mode Asset.
    #[error("the file {path} is not a Debug Mode Asset: {reason}")]
    Asset {
        /// The path of the file.
        path: VfsPath,
        /// The reason that the bytes hold no header of a Debug Mode Asset.
        #[source]
        reason: HeaderError,
    },
}
