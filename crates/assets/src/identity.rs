// SPDX-License-Identifier: GPL-3.0-or-later

//! The Asset Id, and the hash that this crate fixes for the disk.

use core::fmt;

/// Offset basis of the hash function.
const OFFSET_BASIS: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;

/// Prime of the hash function.
const PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;

/// Bytes of an Asset Id.
pub(crate) const ID_LEN: usize = 16;

/// The value that names one asset inside its bundle.
///
/// The id is computed from the request itself: the source path or the blob
/// bytes, and the canonical text of the Processor Settings. It is known before
/// the asset exists, it depends on no other asset, and two requests that must
/// share an asset compute one value.
///
/// The Members of a Bundle ascend by id, so the layout of a file follows from
/// its set of requests and not from the order that they arrive in. A
/// collision merges two requests into one asset.
///
/// No value is reserved: an id always names an asset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AssetId(u128);

impl AssetId {
    /// Returns the id of the asset whose canonical parts are `parts`.
    ///
    /// Each part contributes its length and then its bytes, so two requests
    /// whose parts differ give different ids. The function is FNV-1a and it is
    /// fixed by this crate, so a toolchain upgrade cannot change the bytes of a
    /// cook.
    #[must_use]
    pub fn of(parts: &[&[u8]]) -> Self {
        Self(hash(parts))
    }

    /// Returns the bytes that a Bundle stores for this id.
    pub(crate) fn to_le_bytes(self) -> [u8; ID_LEN] {
        self.0.to_le_bytes()
    }

    /// Returns the id that `bytes` hold.
    pub(crate) fn from_le_bytes(bytes: [u8; ID_LEN]) -> Self {
        Self(u128::from_le_bytes(bytes))
    }

    /// Returns the id that `text` spells as 32 lowercase hex characters, or
    /// `None` when it spells none.
    ///
    /// A Debug Bundle names a Debug Mode Asset by the [Display] of its Asset Id,
    /// and the Bundle Record keeps the same spelling, so this function reads that
    /// spelling back.
    #[must_use]
    pub fn from_hex(text: &str) -> Option<Self> {
        if text.len() != 32 {
            return None;
        }

        let mut value = 0u128;
        for byte in text.bytes() {
            let digit = match byte {
                b'0'..=b'9' => byte - b'0',
                b'a'..=b'f' => byte - b'a' + 10,
                _ => return None,
            };
            value = (value << 4) | u128::from(digit);
        }
        Some(Self(value))
    }
}

impl fmt::Display for AssetId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:032x}", self.0)
    }
}

/// The id of a blob that a processor decoded, which is the hash of its bytes.
///
/// A blob carries no name, so its bytes are its id. Only [`blob_hash`] mints
/// one, so a value that names no blob cannot exist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlobHash(u128);

impl BlobHash {
    /// Returns the bytes of this id, so a request names it in its canonical
    /// parts.
    #[must_use]
    pub fn to_le_bytes(self) -> [u8; ID_LEN] {
        self.0.to_le_bytes()
    }
}

/// Returns the id of the blob that `bytes` hold.
///
/// A processor that decodes an image from the bytes of a source file names the
/// image by this value, because a blob carries no name. Two blobs with equal
/// bytes give one id, so two materials that read one image share one asset, and
/// two images that one name of the file covers stay apart.
///
/// The value covers the encoded bytes and not the pixels, so one image in two
/// encodings gives two ids. It is a 128-bit hash and not a digest, so a
/// collision merges two images into one asset and a material then draws the
/// wrong texture without an error.
#[must_use]
pub fn blob_hash(bytes: &[u8]) -> BlobHash {
    BlobHash(hash(&[bytes]))
}

/// Returns the id of the blob whose bytes are `parts` in order.
///
/// Each part contributes its length and then its bytes, under the same hash
/// function as [`blob_hash`], so one part gives the same value as `blob_hash`
/// over its bytes, and a caller with several buffers hashes them without
/// concatenation.
///
/// It is a 128-bit hash and not a digest, so a collision merges two blobs into
/// one asset and a caller then reads the wrong bytes without an error.
#[must_use]
pub fn blob_hash_parts(parts: &[&[u8]]) -> BlobHash {
    BlobHash(hash(parts))
}

/// The hash of one source file that a Member of a Debug Bundle was packed from.
///
/// The Bundle Record holds a Source Hash for every file that a Member was packed
/// from, so a second cook tells a changed source from an unchanged one. Only
/// [`source_hash`] mints one, so a Source Hash and a [`BlobHash`] can never be
/// paired by accident.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceHash(u128);

impl fmt::Display for SourceHash {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:032x}", self.0)
    }
}

/// Returns the Source Hash of `bytes`.
///
/// The hash covers the bytes of the file as they lie on disk, so two cooks that
/// read one unchanged file mint one value. It is a 128-bit hash and not a
/// digest, so a collision keeps a Member that its source no longer matches.
#[must_use]
pub fn source_hash(bytes: &[u8]) -> SourceHash {
    SourceHash(hash(&[bytes]))
}

/// Returns the hash of `parts` under the function that this crate fixes.
fn hash(parts: &[&[u8]]) -> u128 {
    let mut state = OFFSET_BASIS;
    for part in parts {
        let len = part.len() as u64;
        for byte in len.to_le_bytes().iter().chain(part.iter()) {
            state ^= u128::from(*byte);
            state = state.wrapping_mul(PRIME);
        }
    }
    state
}
