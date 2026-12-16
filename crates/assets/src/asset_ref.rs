// SPDX-License-Identifier: GPL-3.0-or-later

//! The Asset Ref: what a payload stores to reach a Member of its bundle.

use core::fmt;
use core::marker::PhantomData;

use speedy::{Context, Readable, Reader, Writable, Writer};
use uuid::Uuid;

use crate::identity::ID_LEN;
use crate::{Asset, AssetId};

/// Bytes of the Asset Type Id that every ref stores.
const TYPE_ID_LEN: usize = 16;

/// The Asset Ref: what a payload stores to reach a Member of its bundle.
///
/// A ref names a Member of its own bundle by the Asset Id of the request that
/// produced it. It carries the asset type `A` that it reaches in its type and
/// the Asset Type Id of that Member in its bytes, so a ref that names another
/// type than the one it reaches is told apart from the payload that holds it.
///
/// The ref holds no behaviour beyond its two values: the Bundle that owns the
/// bytes loads the Member that the ref names, so a reference has no way to reach
/// another file and it survives any reordering of the entries.
///
/// A ref of `()` names no asset type: it is the form that a value holding refs
/// of several types gives, and no Bundle loads it.
pub struct AssetRef<A> {
    asset_type: Uuid,
    id: AssetId,
    asset: PhantomData<fn() -> A>,
}

impl<A> AssetRef<A> {
    /// Returns the Asset Type Id of the Member that this ref names.
    #[must_use]
    pub fn asset_type(&self) -> Uuid {
        self.asset_type
    }

    /// Returns the Asset Id of the Member that this ref names.
    #[must_use]
    pub fn id(&self) -> AssetId {
        self.id
    }

    /// Returns this ref as the one that names no asset type.
    #[must_use]
    pub(crate) fn erased(self) -> AssetRef<()> {
        AssetRef {
            asset_type: self.asset_type,
            id: self.id,
            asset: PhantomData,
        }
    }
}

impl AssetRef<()> {
    /// Refers to the Member of the asset type `A` that the request of `id`
    /// produced, in the bundle that holds the payload.
    ///
    /// The ref survives any reordering of the entries of that bundle, because
    /// the id follows from the request and not from the layout.
    #[must_use]
    pub fn new<A: Asset>(id: AssetId) -> AssetRef<A> {
        AssetRef {
            asset_type: A::TYPE,
            id,
            asset: PhantomData,
        }
    }

    /// Returns the Asset Ref of the Member of the asset type `A` that a payload
    /// table records under `asset_type` and `id`, or `None` when that Member is
    /// of another asset type.
    #[must_use]
    pub(crate) fn of_type<A: Asset>(asset_type: Uuid, id: AssetId) -> Option<AssetRef<A>> {
        (asset_type == A::TYPE).then(|| AssetRef::new::<A>(id))
    }
}

impl<A> Clone for AssetRef<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for AssetRef<A> {}

impl<A> fmt::Debug for AssetRef<A> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AssetRef")
            .field("asset_type", &self.asset_type)
            .field("id", &self.id)
            .finish()
    }
}

impl<A> PartialEq for AssetRef<A> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.asset_type == other.asset_type
    }
}

impl<A> Eq for AssetRef<A> {}

impl<A, C: Context> Writable<C> for AssetRef<A> {
    fn write_to<W: ?Sized + Writer<C>>(&self, writer: &mut W) -> Result<(), C::Error> {
        writer.write_bytes(self.asset_type.as_bytes())?;
        writer.write_bytes(&self.id.to_le_bytes())
    }

    fn bytes_needed(&self) -> Result<usize, C::Error> {
        Ok(TYPE_ID_LEN + ID_LEN)
    }
}

impl<'a, A, C: Context> Readable<'a, C> for AssetRef<A> {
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
