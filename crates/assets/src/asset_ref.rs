//! The Asset Ref: what a payload stores to reach a Dependent Asset.

use core::fmt;
use core::marker::PhantomData;

use speedy::{Context, Readable, Reader, Writable, Writer};
use uuid::Uuid;
use vfs::VfsPath;

use crate::file::{AssetFile, DecodeError};
use crate::{Asset, RequestIdentity};

/// Tag of the ref to a Subasset of the same Asset File.
const SUBASSET: u8 = 0;

/// Tag of the ref to the Main Asset of another Asset File.
const MAIN_ASSET: u8 = 1;

/// Bytes of the Asset Type Id that every ref stores.
const TYPE_ID_LEN: usize = 16;

/// The Asset Ref: what a payload stores to reach a Dependent Asset.
///
/// A ref names a Subasset of its own Asset File by the identity of the request
/// that produced it, or it names the virtual path of another Asset File whose
/// Main Asset it reaches. It holds the Asset Type Id of the Dependent Asset that
/// it reaches, so a ref that is read as another type is told apart from the
/// payload that holds it.
pub struct AssetRef<T> {
    target: Target,
    asset_type: Uuid,
    asset: PhantomData<fn() -> T>,
}

impl<T> AssetRef<T> {
    /// Returns the identity of the Subasset that this ref names, when it names
    /// an entry of the Asset File that holds the payload.
    ///
    /// A ref to another Asset File gives `None`, because it names no entry of
    /// the file that holds the payload.
    #[must_use]
    pub fn identity(&self) -> Option<RequestIdentity> {
        match self.target {
            Target::Subasset { identity } => Some(identity),
            Target::MainAsset(_) => None,
        }
    }
}

impl<T: Asset> AssetRef<T> {
    /// Refers to the Subasset that the request of `identity` produced, in the
    /// Asset File that holds the payload.
    ///
    /// The ref survives any reordering of the entries of that file, because the
    /// identity follows from the request and not from the layout.
    pub fn subasset(identity: RequestIdentity) -> Self {
        Self {
            target: Target::Subasset { identity },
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
    /// that reaches that entry. The loader keeps the set of identities that it
    /// visited and asks [`AssetRef::identity`] which Subasset this ref names.
    ///
    /// # Errors
    ///
    /// Returns a [`DecodeError`] when the Asset Type Id of the ref differs from
    /// the one of `T`, when no entry answers to the identity of a local ref,
    /// when that entry holds another asset type than the ref or another version
    /// of it, or when its payload does not decode as `T`.
    pub fn resolve(&self, file: &AssetFile<'_>) -> Result<Resolved<T>, DecodeError> {
        if self.asset_type != T::TYPE {
            return Err(DecodeError::RefType {
                found: self.asset_type,
            });
        }
        match &self.target {
            Target::Subasset { identity } => match file.decode_identity::<T>(*identity) {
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
            Target::Subasset { identity } => {
                writer.write_u8(SUBASSET)?;
                writer.write_bytes(self.asset_type.as_bytes())?;
                writer.write_u64(identity.value())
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
                Target::Subasset { .. } => core::mem::size_of::<u64>(),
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
                let value = reader.read_u64()?;
                let identity = RequestIdentity::from_value(value).ok_or_else(|| {
                    C::Error::from(speedy::Error::custom(
                        "an asset ref names the main asset as a subasset",
                    ))
                })?;
                Target::Subasset { identity }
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
    /// The Subasset that the request of `identity` produced, in the Asset File
    /// that holds the payload.
    Subasset { identity: RequestIdentity },
    /// The Main Asset of the Asset File at `path`.
    MainAsset(VfsPath),
}
