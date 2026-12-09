//! The Asset Ref: what a payload stores to reach a Dependent Asset.

use core::fmt;
use core::marker::PhantomData;

use speedy::{Context, Readable, Reader, Writable, Writer};
use uuid::Uuid;
use vfs::VfsPath;

use crate::Asset;
use crate::file::{AssetFile, DecodeError};

/// Tag of the ref to a Subasset of the same Asset File.
const SUBASSET: u8 = 0;

/// Tag of the ref to the Main Asset of another Asset File.
const MAIN_ASSET: u8 = 1;

/// Bytes of the Asset Type Id that every ref stores.
const TYPE_ID_LEN: usize = 16;

/// The Asset Ref: what a payload stores to reach a Dependent Asset.
///
/// A ref is a local index into its own Asset File, or the virtual path of
/// another Asset File whose Main Asset it reaches. It holds the Asset Type Id of
/// the Dependent Asset that it reaches, so a ref that is read as another type is
/// told apart from the payload that holds it.
pub struct AssetRef<T> {
    target: Target,
    asset_type: Uuid,
    asset: PhantomData<fn() -> T>,
}

impl<T> AssetRef<T> {
    /// Returns the index of the entry that this ref names, when it names an
    /// entry of the Asset File that holds the payload.
    ///
    /// A ref to another Asset File gives `None`, because it names no entry of
    /// the file that holds the payload.
    pub fn local_index(&self) -> Option<usize> {
        match self.target {
            Target::Subasset { index } => Some(index),
            Target::MainAsset(_) => None,
        }
    }
}

impl<T: Asset> AssetRef<T> {
    /// Refers to the Subasset at `index` of the Asset File that holds the
    /// payload.
    ///
    /// # Panics
    ///
    /// Panics when `index` is 0, because index 0 names the Main Asset of that
    /// file and not a Subasset, or when `index` does not fit in a table.
    pub fn subasset(index: usize) -> Self {
        assert!(index > 0, "a subasset index is above the main asset");
        assert!(
            u32::try_from(index).is_ok(),
            "an asset ref index fits in a table"
        );
        Self {
            target: Target::Subasset { index },
            asset_type: T::TYPE,
            asset: PhantomData,
        }
    }

    /// Refers to the Main Asset of the Asset File at `path`.
    pub fn main_asset(path: VfsPath) -> Self {
        Self {
            target: Target::MainAsset(path),
            asset_type: T::TYPE,
            asset: PhantomData,
        }
    }

    /// Decodes the Dependent Asset that this ref reaches.
    ///
    /// A local ref decodes the entry that it names in `file`. A ref to another
    /// Asset File yields the virtual path of that file instead, because this
    /// crate opens no file: the caller opens it and decodes its Main Asset.
    ///
    /// This ref cannot see the entry that holds it, so it does not detect a ref
    /// that reaches that entry. The loader keeps the set of entries that it
    /// visited and asks [`AssetRef::local_index`] where this ref points.
    ///
    /// # Errors
    ///
    /// Returns a [`DecodeError`] when the Asset Type Id of the ref differs from
    /// the one of `T`, when the file holds no entry at the index of a local
    /// ref, when that entry holds another asset type than the ref or another
    /// version of it, or when its payload does not decode as `T`.
    pub fn resolve(&self, file: &AssetFile<'_>) -> Result<Resolved<T>, DecodeError> {
        if self.asset_type != T::TYPE {
            return Err(DecodeError::RefType {
                found: self.asset_type,
            });
        }
        match &self.target {
            Target::Subasset { index } => match file.decode::<T>(*index) {
                Ok(asset) => Ok(Resolved::Subasset(asset)),
                Err(DecodeError::Type { found }) => Err(DecodeError::RefEntry {
                    reference: self.asset_type,
                    entry: found,
                }),
                Err(error) => Err(error),
            },
            Target::MainAsset(path) => Ok(Resolved::File(path.clone())),
        }
    }
}

impl<T> Clone for AssetRef<T> {
    fn clone(&self) -> Self {
        Self {
            target: self.target.clone(),
            asset_type: self.asset_type,
            asset: PhantomData,
        }
    }
}

impl<T> fmt::Debug for AssetRef<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AssetRef")
            .field("target", &self.target)
            .field("asset_type", &self.asset_type)
            .finish()
    }
}

impl<T> PartialEq for AssetRef<T> {
    fn eq(&self, other: &Self) -> bool {
        self.target == other.target && self.asset_type == other.asset_type
    }
}

impl<T> Eq for AssetRef<T> {}

impl<T, C: Context> Writable<C> for AssetRef<T> {
    fn write_to<W: ?Sized + Writer<C>>(&self, writer: &mut W) -> Result<(), C::Error> {
        match &self.target {
            Target::Subasset { index } => {
                writer.write_u8(SUBASSET)?;
                writer.write_bytes(self.asset_type.as_bytes())?;
                writer.write_u32(u32::try_from(*index).expect("an asset ref index fits in a table"))
            }
            Target::MainAsset(path) => {
                writer.write_u8(MAIN_ASSET)?;
                writer.write_bytes(self.asset_type.as_bytes())?;
                path.write_to(writer)
            }
        }
    }

    fn bytes_needed(&self) -> Result<usize, C::Error> {
        Ok(1 + TYPE_ID_LEN
            + match &self.target {
                Target::Subasset { .. } => core::mem::size_of::<u32>(),
                Target::MainAsset(path) => Writable::<C>::bytes_needed(path)?,
            })
    }
}

impl<'a, T, C: Context> Readable<'a, C> for AssetRef<T> {
    fn read_from<R: Reader<'a, C>>(reader: &mut R) -> Result<Self, C::Error> {
        let tag = reader.read_u8()?;
        let mut asset_type = [0u8; TYPE_ID_LEN];
        reader.read_bytes(&mut asset_type)?;
        let asset_type = Uuid::from_bytes(asset_type);

        let target = match tag {
            SUBASSET => {
                let index = usize::try_from(reader.read_u32()?).map_err(|_| {
                    C::Error::from(speedy::Error::custom(
                        "the asset ref index is larger than this target holds",
                    ))
                })?;
                if index == 0 {
                    return Err(C::Error::from(speedy::Error::custom(
                        "an asset ref names the main asset as a subasset",
                    )));
                }
                Target::Subasset { index }
            }
            MAIN_ASSET => Target::MainAsset(VfsPath::read_from(reader)?),
            tag => {
                return Err(C::Error::from(speedy::Error::custom(format!(
                    "unknown asset ref tag {tag}"
                ))));
            }
        };

        Ok(Self {
            target,
            asset_type,
            asset: PhantomData,
        })
    }
}

/// What an Asset Ref reaches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolved<T> {
    /// The Subasset of the same Asset File, decoded.
    Subasset(T),
    /// The virtual path of the Asset File whose Main Asset the ref reaches.
    File(VfsPath),
}

/// The Dependent Asset that an Asset Ref names.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Target {
    /// The asset at `index` of the Asset File that holds the payload.
    Subasset { index: usize },
    /// The Main Asset of the Asset File at `path`.
    MainAsset(VfsPath),
}
