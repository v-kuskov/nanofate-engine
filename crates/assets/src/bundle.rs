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
    decode_payload, payload_hash_of,
};
use crate::{Asset, AssetId, AssetRef, BlobHash, blob_hash};

/// A Bundle that the VFS gave to a caller.
///
/// One open reads the source of the value once. A Bundle file gives its mapped
/// bytes and the position of every Member, and a Debug Bundle gives the name,
/// the type, the version and the payload size of every Member and the path of
/// its Debug Mode Asset. Every query answers from that prepared state, and the
/// value reads a file again only to load the one Debug Mode Asset that a query
/// of a Debug Bundle needs.
#[derive(Clone)]
pub struct Bundle {
    /// The VFS that holds the location of the Bundle, which a Debug Bundle reads
    /// its Debug Mode Assets through.
    vfs: Vfs,
    /// Every Member of the Bundle, ascending by Asset Id.
    members: Vec<BundleMember>,
    /// Every name of the Bundle with the Asset Id that it reaches, ascending by
    /// name.
    names: Vec<(String, AssetId)>,
    /// Where the payload of each Member lies, in the order of the roster.
    store: Store,
}

/// Where the payloads of the Members of a Bundle lie.
#[derive(Clone)]
enum Store {
    /// The bytes of the Bundle file.
    File(FileStore),
    /// The Debug Bundle that lies at the location.
    Debug(DebugStore),
}

/// The bytes of a Bundle file, with the offset of the payload of each Member.
#[derive(Clone)]
struct FileStore {
    /// The bytes of the file.
    bytes: Bytes,
    /// The offset of the payload of each Member, in the order of the roster.
    offsets: Vec<u64>,
}

/// The Debug Mode Asset of each Member of a Debug Bundle.
#[derive(Clone)]
struct DebugStore {
    /// The path of the Debug Mode Asset of each Member, in the order of the
    /// roster.
    paths: Vec<VfsPath>,
}

/// One Debug Mode Asset that a Debug Bundle holds, as the open prepared it: the
/// header of its file, the size of its payload, and the path of the file.
struct Prepared {
    /// The Asset Type Id that the header names.
    asset_type: Uuid,
    /// The payload version that the header names.
    version: u32,
    /// Bytes of the payload that follow the header.
    size: u64,
    /// The path of the Debug Mode Asset.
    path: VfsPath,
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
        if let Some(debug) = Self::open_debug(vfs, path)? {
            return Ok(debug);
        }
        Self::read(vfs, &file_beside(path)?)
    }

    /// Opens the Bundle file that `path` names in `vfs`, parses its two tables
    /// once, and keeps the mapped bytes and the position of every Member.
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
        let (members, names, offsets) = {
            let file = AssetFile::open(&bytes).map_err(BundleError::Open)?;
            let mut members = Vec::with_capacity(file.len());
            let mut names = Vec::new();
            let mut offsets = Vec::with_capacity(file.len());
            for info in file.members() {
                if let Some(name) = info.name() {
                    names.push((name.to_owned(), info.id()));
                }
                offsets.push(info.offset());
                members.push(BundleMember::of(info));
            }
            names.sort_by(|left, right| left.0.cmp(&right.0));
            (members, names, offsets)
        };
        Ok(Self {
            vfs: vfs.clone(),
            members,
            names,
            store: Store::File(FileStore { bytes, offsets }),
        })
    }

    /// Opens the Debug Bundle at `directory`, or returns `None` when the
    /// directory holds none.
    ///
    /// The Name Index decides whether a Debug Bundle lies there. A cook writes
    /// it after every Debug Mode Asset of the bundle, so a directory that holds
    /// no Name Index holds no Debug Bundle that a reader serves.
    ///
    /// The call reads the Name Index, the directory listing, and the header and
    /// the size of every Debug Mode Asset, and keeps no byte buffer of any of
    /// them, so no file of the directory stays open. The roster keeps the path
    /// of each Debug Mode Asset, so a query reads the one file that it needs. A
    /// Member takes the name that reaches it, and where two names reach one
    /// Member, the last name wins, as the name table ascends by name.
    ///
    /// # Errors
    ///
    /// Returns the reason that a Debug Bundle that lies there does not open.
    fn open_debug(vfs: &Vfs, directory: &VfsPath) -> Result<Option<Self>, BundleError> {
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
        let mut prepared: BTreeMap<AssetId, Prepared> = BTreeMap::new();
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
            let size = (bytes.len() - HEADER_LEN) as u64;
            prepared.insert(
                id,
                Prepared {
                    asset_type,
                    version,
                    size,
                    path,
                },
            );
        }

        let mut named: BTreeMap<AssetId, String> = BTreeMap::new();
        for (name, id) in &names {
            named.insert(*id, name.clone());
        }
        let mut members = Vec::with_capacity(prepared.len());
        let mut paths = Vec::with_capacity(prepared.len());
        for (id, member) in prepared {
            members.push(BundleMember {
                id,
                asset_type: member.asset_type,
                version: member.version,
                name: named.get(&id).cloned(),
                storage: Storage::Stored { size: member.size },
            });
            paths.push(member.path);
        }

        Ok(Some(Self {
            vfs: vfs.clone(),
            members,
            names: names.into_iter().collect(),
            store: Store::Debug(DebugStore { paths }),
        }))
    }

    /// Returns the hash of the payload of the Member `id`, as its processor
    /// wrote it and before any storage compressed it, or `None` when the Bundle
    /// holds no Member of that Asset Id or its payload does not read.
    ///
    /// A Bundle file and a Debug Bundle of one Bundle store one payload
    /// differently, so this value tells a Member that the two agree on from one
    /// that they do not.
    ///
    /// A Bundle file hashes the payload out of the bytes that it opened with. A
    /// Debug Bundle reads the one Debug Mode Asset that holds the Member, checks
    /// its header against the type and the version that it prepared, hashes the
    /// payload and drops the bytes.
    #[must_use]
    pub fn payload_hash(&self, id: AssetId) -> Option<BlobHash> {
        let index = self.member_index(id)?;
        let member = &self.members[index];
        match &self.store {
            Store::File(file) => payload_hash_of(&file.bytes, file.offsets[index], member.storage),
            Store::Debug(debug) => {
                let payload = self.debug_payload(member, &debug.paths[index]).ok()?;
                Some(blob_hash(&payload))
            }
        }
    }

    /// Returns the Asset Ref of the Member of the asset type `A` that `name`
    /// reaches, or `None` when the Bundle holds no such name or the Member that
    /// it holds is of another asset type.
    ///
    /// The ref carries `A`, so `Bundle::load` decodes the payload that the name
    /// holds with no type argument at the call site. The lookup decodes no
    /// payload.
    #[must_use]
    pub fn get<A: Asset>(&self, name: &str) -> Option<AssetRef<A>> {
        let index = self
            .names
            .binary_search_by(|(held, _)| held.as_str().cmp(name))
            .ok()?;
        let id = self.names[index].1;
        let member = &self.members[self.member_index(id)?];
        AssetRef::of_type(member.asset_type, id)
    }

    /// Decodes the Member that `reference` names.
    ///
    /// A Bundle file decodes the payload out of the bytes that it opened with
    /// and reads no file. A Debug Bundle reads the one Debug Mode Asset that
    /// holds the Member, checks its header against the type and the version that
    /// it prepared, decodes the payload and drops the bytes.
    ///
    /// # Errors
    ///
    /// Returns a `DecodeError` when the Asset Type Id of `reference` differs from
    /// the one of `A`, when the Bundle holds no Member with the Asset Id of the
    /// ref, when that Member holds another type than the ref or another version
    /// of it, when its payload does not decode as `A`, and when the file of a
    /// Debug Mode Asset does not read or does not hold the header that the open
    /// prepared.
    pub fn load<A: Asset>(&self, reference: AssetRef<A>) -> Result<A, DecodeError> {
        let index = self
            .member_index(reference.id())
            .ok_or(DecodeError::Id { id: reference.id() })?;
        let member = &self.members[index];
        agrees::<A>(reference, member.asset_type, member.version)?;
        match &self.store {
            Store::File(file) => {
                decode_payload::<A>(&file.bytes, file.offsets[index], member.storage)
            }
            Store::Debug(debug) => {
                let payload = self.debug_payload(member, &debug.paths[index])?;
                let size = payload.len() as u64;
                decode_payload::<A>(&payload, 0, Storage::Stored { size })
            }
        }
    }

    /// Gives every Member that the Bundle holds, ascending by Asset Id, and
    /// decodes no payload.
    #[must_use]
    pub fn members(&self) -> &[BundleMember] {
        &self.members
    }

    /// Returns the index in the roster of the Member `id`.
    fn member_index(&self, id: AssetId) -> Option<usize> {
        self.members
            .binary_search_by_key(&id, BundleMember::id)
            .ok()
    }

    /// Returns the payload of the Member `member` of a Debug Bundle, after the
    /// header of the Debug Mode Asset at `path` agrees with the type and the
    /// version that the roster prepared.
    ///
    /// The payload is a view of the bytes that the call read, so the bytes live
    /// no longer than the caller keeps the payload.
    ///
    /// # Errors
    ///
    /// Returns `DecodeError::Read` when the VFS gives no bytes for the file,
    /// `DecodeError::Header` when the bytes hold no header of a Debug Mode
    /// Asset, `DecodeError::RefEntry` when the header names another type than
    /// the roster prepared, and `DecodeError::TypeVersion` when it names
    /// another version.
    fn debug_payload(&self, member: &BundleMember, path: &VfsPath) -> Result<Bytes, DecodeError> {
        let bytes = self.vfs.load(path).map_err(|source| DecodeError::Read {
            path: path.clone(),
            source,
        })?;
        let (asset_type, version) =
            debug::header(&bytes).map_err(|reason| DecodeError::Header {
                path: path.clone(),
                reason,
            })?;
        if asset_type != member.asset_type {
            return Err(DecodeError::RefEntry {
                reference: member.asset_type,
                entry: asset_type,
            });
        }
        if version != member.version {
            return Err(DecodeError::TypeVersion {
                expected: member.version,
                found: version,
            });
        }
        Ok(bytes.slice(HEADER_LEN..))
    }
}

impl fmt::Debug for Bundle {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Bundle")
            .field("members", &self.members.len())
            .finish()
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
