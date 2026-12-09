//! The Asset Ref: what a payload stores to reach a Dependent Asset.

use core::fmt;
use core::marker::PhantomData;

use speedy::{Context, Readable, Reader, Writable, Writer};
use vfs::VfsPath;

use crate::Asset;
use crate::file::{AssetFile, DecodeError};

/// Tag of the ref to a Subasset of the same Asset File.
const SUBASSET: u8 = 0;

/// Tag of the ref to the Main Asset of another Asset File.
const MAIN_ASSET: u8 = 1;

/// The Asset Ref: what a payload stores to reach a Dependent Asset.
///
/// A ref is a local index into its own Asset File, or the virtual path of
/// another Asset File whose Main Asset it reaches. It holds no Asset Type Id,
/// because the table entry of the asset that it points at holds the type.
pub struct AssetRef<T> {
    target: Target,
    asset: PhantomData<fn() -> T>,
}

impl<T> AssetRef<T> {
    /// Refers to the asset at `index` of the Asset File that holds the payload.
    ///
    /// Index 0 names the Main Asset of that file and an index above 0 names one
    /// of its Subassets.
    ///
    /// # Panics
    ///
    /// Panics when `index` is larger than the entry count that a trailer holds.
    pub fn subasset(index: usize) -> Self {
        assert!(
            u32::try_from(index).is_ok(),
            "an asset ref index fits in a table"
        );
        Self {
            target: Target::Subasset { index },
            asset: PhantomData,
        }
    }

    /// Refers to the Main Asset of the Asset File at `path`.
    pub fn main_asset(path: VfsPath) -> Self {
        Self {
            target: Target::MainAsset(path),
            asset: PhantomData,
        }
    }
}

impl<T: Asset> AssetRef<T> {
    /// Decodes the Dependent Asset that this ref reaches.
    ///
    /// A local ref decodes the entry that it names in `file`. A ref to another
    /// Asset File yields the virtual path of that file instead, because this
    /// crate opens no file: the caller opens it and decodes its Main Asset.
    ///
    /// # Errors
    ///
    /// Returns a [`DecodeError`] when the file holds no entry at the index of a
    /// local ref, when that entry holds another asset type or another version
    /// of it, or when its payload does not decode as `T`.
    pub fn resolve(&self, file: &AssetFile<'_>) -> Result<Resolved<T>, DecodeError> {
        match &self.target {
            Target::Subasset { index } => file.decode::<T>(*index).map(Resolved::Subasset),
            Target::MainAsset(path) => Ok(Resolved::File(path.clone())),
        }
    }
}

impl<T> Clone for AssetRef<T> {
    fn clone(&self) -> Self {
        Self {
            target: self.target.clone(),
            asset: PhantomData,
        }
    }
}

impl<T> fmt::Debug for AssetRef<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("AssetRef")
            .field(&self.target)
            .finish()
    }
}

impl<T> PartialEq for AssetRef<T> {
    fn eq(&self, other: &Self) -> bool {
        self.target == other.target
    }
}

impl<T> Eq for AssetRef<T> {}

impl<T, C: Context> Writable<C> for AssetRef<T> {
    fn write_to<W: ?Sized + Writer<C>>(&self, writer: &mut W) -> Result<(), C::Error> {
        match &self.target {
            Target::Subasset { index } => {
                writer.write_u8(SUBASSET)?;
                writer.write_u32(u32::try_from(*index).expect("an asset ref index fits in a table"))
            }
            Target::MainAsset(path) => {
                writer.write_u8(MAIN_ASSET)?;
                path.write_to(writer)
            }
        }
    }

    fn bytes_needed(&self) -> Result<usize, C::Error> {
        Ok(1 + match &self.target {
            Target::Subasset { .. } => core::mem::size_of::<u32>(),
            Target::MainAsset(path) => Writable::<C>::bytes_needed(path)?,
        })
    }
}

impl<'a, T, C: Context> Readable<'a, C> for AssetRef<T> {
    fn read_from<R: Reader<'a, C>>(reader: &mut R) -> Result<Self, C::Error> {
        let target = match reader.read_u8()? {
            SUBASSET => Target::Subasset {
                index: usize::try_from(reader.read_u32()?).map_err(|_| {
                    C::Error::from(speedy::Error::custom(
                        "the asset ref index is larger than this target holds",
                    ))
                })?,
            },
            MAIN_ASSET => Target::MainAsset(VfsPath::read_from(reader)?),
            tag => {
                return Err(C::Error::from(speedy::Error::custom(format!(
                    "unknown asset ref tag {tag}"
                ))));
            }
        };

        Ok(Self {
            target,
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
