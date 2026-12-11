// SPDX-License-Identifier: GPL-3.0-or-later

//! The Asset Ref: what a payload stores to reach a Member of its bundle.

use speedy::{Context, Readable, Reader, Writable, Writer};
use uuid::Uuid;

use crate::identity::ID_LEN;
use crate::{Asset, AssetId};

/// Bytes of the Asset Type Id that every ref stores.
const TYPE_ID_LEN: usize = 16;

/// The Asset Ref: what a payload stores to reach a Member of its bundle.
///
/// A ref names a Member of its own bundle by the Asset Id of the request that
/// produced it. It holds the Asset Type Id of that Member, so a ref that names
/// another type than the one asked for is told apart from the payload that holds
/// it.
///
/// The ref holds no behaviour beyond its two values: the Bundle that owns the
/// bytes loads the Member that the ref names, so a reference has no way to reach
/// another file and it survives any reordering of the entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssetRef {
    asset_type: Uuid,
    id: AssetId,
}

impl AssetRef {
    /// Refers to the Member of the asset type `A` that the request of `id`
    /// produced, in the bundle that holds the payload.
    ///
    /// The ref survives any reordering of the entries of that bundle, because
    /// the id follows from the request and not from the layout.
    #[must_use]
    pub fn new<A: Asset>(id: AssetId) -> Self {
        Self {
            asset_type: A::TYPE,
            id,
        }
    }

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

    /// Refers to the Member that a payload table records under `asset_type` and
    /// `id`.
    ///
    /// A Bundle reads a row of its table with this constructor, so the ref of a
    /// name carries the type that the row records and no caller names a type to
    /// ask for a name.
    #[must_use]
    pub(crate) fn recorded(asset_type: Uuid, id: AssetId) -> Self {
        Self { asset_type, id }
    }
}

impl<C: Context> Writable<C> for AssetRef {
    fn write_to<W: ?Sized + Writer<C>>(&self, writer: &mut W) -> Result<(), C::Error> {
        writer.write_bytes(self.asset_type.as_bytes())?;
        writer.write_bytes(&self.id.to_le_bytes())
    }

    fn bytes_needed(&self) -> Result<usize, C::Error> {
        Ok(TYPE_ID_LEN + ID_LEN)
    }
}

impl<'a, C: Context> Readable<'a, C> for AssetRef {
    fn read_from<R: Reader<'a, C>>(reader: &mut R) -> Result<Self, C::Error> {
        let mut asset_type = [0u8; TYPE_ID_LEN];
        reader.read_bytes(&mut asset_type)?;
        let mut id = [0u8; ID_LEN];
        reader.read_bytes(&mut id)?;

        Ok(Self {
            asset_type: Uuid::from_bytes(asset_type),
            id: AssetId::from_le_bytes(id),
        })
    }
}
