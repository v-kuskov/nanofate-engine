//! The Asset Ref: what a payload stores to reach a Member of its bundle.

use core::fmt;
use core::marker::PhantomData;

use speedy::{Context, Readable, Reader, Writable, Writer};
use uuid::Uuid;

use crate::file::{AssetFile, DecodeError};
use crate::identity::ID_LEN;
use crate::{Asset, AssetId};

/// Bytes of the Asset Type Id that every ref stores.
const TYPE_ID_LEN: usize = 16;

/// The Asset Ref: what a payload stores to reach a Member of its bundle.
///
/// A ref names a Member of its own bundle by the Asset Id of the request that
/// produced it. It holds the Asset Type Id of that Member, so a ref that is read
/// as another type is told apart from the payload that holds it.
pub struct AssetRef<T> {
    asset_type: Uuid,
    id: AssetId,
    asset: PhantomData<fn() -> T>,
}

impl<T> AssetRef<T> {
    /// Returns the Asset Id of the Member that this ref names.
    #[must_use]
    pub fn id(&self) -> AssetId {
        self.id
    }
}

impl<T: Asset> AssetRef<T> {
    /// Refers to the Member that the request of `id` produced, in the bundle
    /// that holds the payload.
    ///
    /// The ref survives any reordering of the entries of that bundle, because
    /// the id follows from the request and not from the layout.
    pub fn new(id: AssetId) -> Self {
        Self {
            asset_type: T::TYPE,
            id,
            asset: PhantomData,
        }
    }

    /// Decodes the Member that this ref names in `file`.
    ///
    /// This ref cannot see the entry that holds it, so it does not detect a ref
    /// that reaches that entry.
    ///
    /// # Errors
    ///
    /// Returns a [`DecodeError`] when the Asset Type Id of the ref differs from
    /// the one of `T`, when the file holds no entry with the id of the ref, when
    /// that entry holds another asset type than the ref or another version of
    /// it, or when its payload does not decode as `T`.
    pub fn resolve(&self, file: &AssetFile<'_>) -> Result<T, DecodeError> {
        if self.asset_type != T::TYPE {
            return Err(DecodeError::RefType {
                expected: T::TYPE,
                found: self.asset_type,
            });
        }
        match file.decode_id::<T>(self.id) {
            Ok(asset) => Ok(asset),
            Err(DecodeError::Type { found }) => Err(DecodeError::RefEntry {
                reference: self.asset_type,
                entry: found,
            }),
            Err(error) => Err(error),
        }
    }
}

impl<T> Clone for AssetRef<T> {
    fn clone(&self) -> Self {
        Self {
            asset_type: self.asset_type,
            id: self.id,
            asset: PhantomData,
        }
    }
}

impl<T> fmt::Debug for AssetRef<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AssetRef")
            .field("asset_type", &self.asset_type)
            .field("id", &self.id)
            .finish()
    }
}

impl<T> PartialEq for AssetRef<T> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.asset_type == other.asset_type
    }
}

impl<T> Eq for AssetRef<T> {}

impl<T, C: Context> Writable<C> for AssetRef<T> {
    fn write_to<W: ?Sized + Writer<C>>(&self, writer: &mut W) -> Result<(), C::Error> {
        writer.write_bytes(self.asset_type.as_bytes())?;
        writer.write_bytes(&self.id.to_le_bytes())
    }

    fn bytes_needed(&self) -> Result<usize, C::Error> {
        Ok(TYPE_ID_LEN + ID_LEN)
    }
}

impl<'a, T, C: Context> Readable<'a, C> for AssetRef<T> {
    fn read_from<R: Reader<'a, C>>(reader: &mut R) -> Result<Self, C::Error> {
        let mut asset_type = [0u8; TYPE_ID_LEN];
        reader.read_bytes(&mut asset_type)?;
        let mut id = [0u8; ID_LEN];
        reader.read_bytes(&mut id)?;

        Ok(Self {
            asset_type: Uuid::from_bytes(asset_type),
            id: AssetId::from_le_bytes(id),
            asset: PhantomData,
        })
    }
}
