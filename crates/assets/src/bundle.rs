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
/// comes from what that call read.
#[derive(Clone)]
pub struct Bundle {
    /// What the caller read.
    form: Form,
}

/// What the value holds, and what the caller read into it.
#[derive(Clone)]
enum Form {
    /// The Bundle file, which the value owns.
    File(Bytes),
    /// The Debug Bundle at the name that the caller gave.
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
    /// Opens the Bundle that `path` names in `vfs`.
    ///
    /// A caller names a Bundle, and not the artifact that holds it: the value
    /// holds whatever lies at that name, a Bundle file or a Debug Bundle, and it
    /// answers the same either way. A path whose final extension is the one of a
    /// Bundle file names that file. Any other path names a location: the Debug
    /// Bundle that lies there answers, and the Bundle file beside it, at that
    /// path with the extension of a Bundle file, answers when no Debug Bundle
    /// lies there.
    ///
    /// A Debug Bundle at a name wins over the file beside it, so a caller that
    /// names a location reads the artifact that the last cook wrote there. A
    /// caller that must read one artifact of the two names that artifact itself.
    ///
    /// # Errors
    ///
    /// Returns `BundleError::Read` when the VFS gives no bytes for the file that
    /// the name reaches, `BundleError::Open` when those bytes are not the file
    /// that the writer produces, `BundleError::Path` when the file beside a
    /// location does not name a virtual path, and `BundleError::IndexText`,
    /// `BundleError::IndexToml`, `BundleError::IndexId` or
    /// `BundleError::Asset` when the Debug Bundle that the name reaches does not
    /// hold what a cook writes.
    pub fn open(vfs: &Vfs, path: &VfsPath) -> Result<Self, BundleError> {
        if names_file(path) {
            return Self::read(vfs, path);
        }
        if let Some(debug) = DebugForm::open(vfs, path)? {
            return Ok(Self {
                form: Form::Debug(debug),
            });
        }
        Self::read(vfs, &file_beside(path)?)
    }

    /// Opens the Bundle file that `path` names in `vfs`.
    ///
    /// # Errors
    ///
    /// Returns `BundleError::Read` when the VFS gives no bytes for `path`, which
    /// is what it answers when no file lies there, and `BundleError::Open` when
    /// the bytes are not the file that the writer produces.
    fn read(vfs: &Vfs, path: &VfsPath) -> Result<Self, BundleError> {
        let bytes = vfs.load(path).map_err(|source| BundleError::Read {
            path: path.clone(),
            source,
        })?;
        AssetFile::open(&bytes).map_err(BundleError::Open)?;
        Ok(Self {
            form: Form::File(bytes),
        })
    }

    /// Returns the hash of the payload of the Member `id`, as its processor
    /// wrote it and before any storage compressed it, or `None` when the Bundle
    /// holds no Member of that Asset Id or its payload does not read.
    ///
    /// A Bundle file and a Debug Bundle of one Bundle store one payload
    /// differently, so this value tells a Member that the two agree on from one
    /// that they do not.
    #[must_use]
    pub fn payload_hash(&self, id: AssetId) -> Option<BlobHash> {
        match &self.form {
            Form::File(bytes) => file(bytes).payload_hash(id),
            Form::Debug(debug) => Some(blob_hash(&debug.members.get(&id)?.payload)),
        }
    }

    /// Returns the Asset Ref of the Member that `name` reaches, or `None` when
    /// the Bundle holds no such name.
    ///
    /// The ref carries the Asset Type Id and the Asset Id that the Bundle records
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
    /// the one of `A`, when the Bundle holds no Member with the Asset Id of the
    /// ref, when that Member holds another type than the ref or another version
    /// of it, or when its payload does not decode as `A`.
    pub fn load<A: Asset>(&self, reference: AssetRef) -> Result<A, DecodeError> {
        match &self.form {
            Form::File(bytes) => file(bytes).load(reference),
            Form::Debug(debug) => debug.load(reference),
        }
    }

    /// Gives every Member that the Bundle holds, ascending by Asset Id, and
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

/// Returns whether `path` names a Bundle file, which it does when its final
/// extension is the one of a Bundle file.
fn names_file(path: &VfsPath) -> bool {
    matches!(path.as_str().rsplit_once('.'), Some((_, extension)) if extension == EXTENSION)
}

/// Returns the path of the Bundle file that lies beside the Bundle location
/// `path`, which is `path` with the extension of a Bundle file.
///
/// # Errors
///
/// Returns `BundleError::Path` when that path is longer than a virtual path
/// holds.
fn file_beside(path: &VfsPath) -> Result<VfsPath, BundleError> {
    VfsPath::new(format!("{}.{EXTENSION}", path.as_str())).map_err(|source| BundleError::Path {
        path: path.as_str().to_owned(),
        source,
    })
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
/// The row holds what a Bundle records for a Member, so a caller that lists the
/// Members of a Bundle asks no question about what it read.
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
    /// How the Bundle stores the payload of the Member.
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

    /// Returns how the Bundle stores the payload of the Member.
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
