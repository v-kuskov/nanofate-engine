//! Typed and versioned assets stored in a [`Vfs`].

mod geometry;
mod image;
mod shader;

use std::hash::{Hash, Hasher};

use bytes::Bytes;
use speedy::{LittleEndian, Readable, Reader, Writable, Writer};
use thiserror::Error;
use uuid::Uuid;
use vfs::{Vfs, VfsError, VfsPath};
use xxhash_rust::xxh3;

pub use geometry::*;
pub use image::*;
pub use shader::*;

/// A reason an asset is not available.
#[derive(Debug, Error)]
pub enum AssetError {
    /// The [`Vfs`] rejected the path.
    #[error(transparent)]
    Vfs(#[from] VfsError),
    /// The stored payload is not an asset of the requested type.
    #[error("malformed asset: {0}")]
    Malformed(#[from] speedy::Error),
    /// The stored payload carries a layout version the reader does not read.
    #[error("asset version {found} does not match version {expected}")]
    VersionMismatch {
        /// Layout version the reader requires.
        expected: u32,
        /// Layout version the payload carries.
        found: u32,
    },
}

/// A payload that a [`Vfs`] stores under an [`AssetId`].
///
/// A stored payload starts with a header that names the asset type and its
/// layout version, so a payload of another type or version is rejected before
/// it is decoded.
pub trait Asset: for<'a> Readable<'a, LittleEndian> + Writable<LittleEndian> {
    /// Extension of the stored file, without the dot.
    const EXTENSION: &'static str;
    /// Unique identifier of the asset type.
    const TYPE: Uuid;
    /// Layout version of the stored payload.
    const VERSION: u32;
}

/// Hashed [`AssetId`] that names the stored file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AssetCacheId(u64);

/// Identifies one asset of type `T`.
pub trait AssetId<T: Asset>: Hash {
    /// Hashes the id into the name of the stored file.
    fn cache_id(&self) -> AssetCacheId {
        let mut hasher = xxh3::Xxh3Default::new();
        self.hash(&mut hasher);
        AssetCacheId(hasher.finish())
    }
}

const ASSET_MAGIC: &[u8; 4] = b"DASS";

struct AssetHeader {
    magic: [u8; 4],
    asset_type: u128,
    version: u32,
}

impl<'a> Readable<'a, LittleEndian> for AssetHeader {
    fn read_from<R: Reader<'a, LittleEndian>>(reader: &mut R) -> Result<Self, speedy::Error> {
        let mut magic = [0u8; 4];
        reader.read_bytes(&mut magic)?;
        Ok(Self {
            magic,
            asset_type: reader.read_u128()?,
            version: reader.read_u32()?,
        })
    }
}

impl AssetHeader {
    fn check<T: Asset>(self) -> Result<u32, AssetError> {
        if &self.magic != ASSET_MAGIC {
            return Err(speedy::Error::custom("invalid asset magic").into());
        }
        if self.asset_type != T::TYPE.as_u128() {
            return Err(speedy::Error::custom("asset type mismatch").into());
        }
        Ok(self.version)
    }
}

struct StoredAsset<T: Asset> {
    asset: T,
}

impl<T: Asset> Writable<LittleEndian> for StoredAsset<T> {
    fn write_to<W: ?Sized + Writer<LittleEndian>>(
        &self,
        writer: &mut W,
    ) -> Result<(), speedy::Error> {
        writer.write_bytes(ASSET_MAGIC)?;
        writer.write_u128(T::TYPE.as_u128())?;
        writer.write_u32(T::VERSION)?;
        writer.write_value(&self.asset)
    }
}

fn stored_path<T: Asset, ID: AssetId<T>>(id: &ID) -> VfsPath {
    VfsPath::new(format!("/cache/{:016x}.{}", id.cache_id().0, T::EXTENSION))
        .expect("asset extension is a valid path component")
}

/// Reads the asset that `id` names.
///
/// # Errors
///
/// Returns [`AssetError::VersionMismatch`] when the stored payload carries
/// another layout version than `T`, and [`AssetError::Malformed`] when it is
/// not a payload of type `T`.
pub async fn load_asset<T: Asset, ID: AssetId<T>>(vfs: &Vfs, id: ID) -> Result<T, AssetError> {
    let path = stored_path::<T, ID>(&id);
    let data = vfs.load(&path).await?;
    let (header, offset) =
        AssetHeader::read_with_length_from_buffer_with_ctx(LittleEndian {}, &data);
    let version = header?.check::<T>()?;
    if version != T::VERSION {
        return Err(AssetError::VersionMismatch {
            expected: T::VERSION,
            found: version,
        });
    }
    Ok(T::read_from_buffer_copying_data(&data[offset..])?)
}

/// Writes `asset` under `id`.
pub async fn save_asset<T: Asset, ID: AssetId<T>>(
    vfs: &Vfs,
    id: ID,
    asset: T,
) -> Result<(), AssetError> {
    let path = stored_path::<T, ID>(&id);
    let data = StoredAsset { asset }.write_to_vec()?;
    vfs.save(&path, Bytes::from(data)).await?;
    Ok(())
}
