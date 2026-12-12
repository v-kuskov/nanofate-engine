// SPDX-License-Identifier: GPL-3.0-or-later

//! The Bundle as a caller holds it: one value that answers by name, by Asset Ref
//! and with its Members, and that a caller opens through the VFS.

use std::{error::Error, fmt, io};

use bytes::Bytes;
use uuid::Uuid;
use vfs::{Vfs, VfsPath};

use crate::file::{AssetFile, DecodeError, Member, OpenError};
use crate::{Asset, AssetId, AssetRef};

/// A Bundle that the VFS gave to a caller.
///
/// The value owns the bytes of the file, so it holds no view into them and it
/// reads the two tables again on every call. [`Bundle::open`] accepted those
/// bytes once, so every answer comes from a file that opened.
#[derive(Clone)]
pub struct Bundle {
    /// The bytes of the file, which the value owns.
    bytes: Bytes,
}

impl Bundle {
    /// Opens the Bundle that `path` names in `vfs`.
    ///
    /// The path is the one that a cook wrote for a Bundle Config, so a caller
    /// that holds the config holds the path of its Bundle.
    ///
    /// # Errors
    ///
    /// Returns [`BundleError::Read`] when the VFS gives no bytes for `path`, and
    /// [`BundleError::Open`] when the bytes are not the file that the writer
    /// produces.
    pub fn open(vfs: &Vfs, path: &VfsPath) -> Result<Self, BundleError> {
        let bytes = vfs.load(path).map_err(|source| BundleError::Read {
            path: path.clone(),
            source,
        })?;
        AssetFile::open(&bytes).map_err(BundleError::Open)?;
        Ok(Self { bytes })
    }

    /// Returns the Asset Ref of the Member that `name` reaches, or `None` when
    /// the Bundle holds no such name.
    ///
    /// The ref carries the Asset Type Id and the Asset Id that the Bundle
    /// records for that Member, so a caller names no asset type to ask for a
    /// name, and [`Bundle::load`] decodes the payload that the name holds. The
    /// lookup decodes no payload.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<AssetRef> {
        self.file().find(name)
    }

    /// Decodes the Member that `reference` names as the asset type `A`.
    ///
    /// # Errors
    ///
    /// Returns a [`DecodeError`] when the Asset Type Id of `reference` differs
    /// from the one of `A`, when the Bundle holds no Member with the Asset Id of
    /// the ref, when that Member holds another type than the ref or another
    /// version of it, or when its payload does not decode as `A`.
    pub fn load<A: Asset>(&self, reference: AssetRef) -> Result<A, DecodeError> {
        self.file().load(reference)
    }

    /// Gives every Member that the Bundle holds, in the order of the payload
    /// table, and decodes no payload.
    #[must_use]
    pub fn members(&self) -> Vec<BundleMember> {
        self.file().members().map(BundleMember::of).collect()
    }

    /// The file that the bytes hold, which [`Bundle::open`] accepted.
    ///
    /// The bytes of the value do not change, so a parse that a call repeats
    /// cannot fail.
    fn file(&self) -> AssetFile<'_> {
        AssetFile::open(&self.bytes).expect("the bytes opened when the Bundle did")
    }
}

impl fmt::Debug for Bundle {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Bundle")
            .field("bytes", &self.bytes.len())
            .finish()
    }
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
}

impl fmt::Display for BundleError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { path, source } => write!(formatter, "{path} does not read: {source}"),
            Self::Open(error) => write!(formatter, "the file is not a Bundle: {error}"),
        }
    }
}

impl Error for BundleError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Read { source, .. } => Some(source),
            Self::Open(error) => Some(error),
        }
    }
}
