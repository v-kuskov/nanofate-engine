//! The identity of a request, and the hash that this crate fixes for the disk.

use core::fmt;
use core::num::NonZeroU64;

/// Offset basis of the hash function.
const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;

/// Prime of the hash function.
const PRIME: u64 = 0x0000_0100_0000_01b3;

/// The identity of the request that produced an entry of an Asset File.
///
/// The identity is computed from the request itself: the source path or the
/// blob bytes, and the canonical text of the Processor Settings. It is known
/// before the entry exists, it depends on no other entry, and two requests that
/// must share an entry compute one value.
///
/// The rows of an Asset File ascend by identity, so the layout of a file
/// follows from its set of requests and not from the order that they arrive in.
/// A collision merges two requests into one entry.
///
/// An identity is never zero: zero names the Main Asset of the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RequestIdentity(NonZeroU64);

impl RequestIdentity {
    /// Returns the identity of the request whose canonical parts are `parts`.
    ///
    /// Each part contributes its length and then its bytes, so two requests
    /// whose parts differ give different identities. The function is FNV-1a and
    /// it is fixed by this crate, so a toolchain upgrade cannot change the bytes
    /// of a cook.
    #[must_use]
    pub fn of(parts: &[&[u8]]) -> Self {
        Self(NonZeroU64::new(hash(parts) | 1).expect("the low bit of a request identity is set"))
    }

    /// Returns the value that the file stores for this identity.
    pub(crate) fn value(self) -> u64 {
        self.0.get()
    }

    /// Returns the identity that `value` names, or `None` when it names the
    /// Main Asset.
    pub(crate) fn from_value(value: u64) -> Option<Self> {
        NonZeroU64::new(value).map(Self)
    }
}

impl fmt::Display for RequestIdentity {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:016x}", self.0)
    }
}

/// Returns the identity of the blob that `bytes` hold.
///
/// A processor that decodes an image from the bytes of a source file names the
/// image by this value, because a blob carries no name. Two blobs with equal
/// bytes give one identity, so two materials that read one image share one
/// Subasset, and two images that one name of the file covers stay apart.
///
/// The value covers the encoded bytes and not the pixels, so one image in two
/// encodings gives two identities. It is a 64-bit hash and not a digest, so a
/// collision merges two images into one Subasset and a material then draws the
/// wrong texture without an error.
#[must_use]
pub fn blob_hash(bytes: &[u8]) -> u64 {
    hash(&[bytes])
}

/// Returns the hash of `parts` under the function that this crate fixes.
fn hash(parts: &[&[u8]]) -> u64 {
    let mut state = OFFSET_BASIS;
    for part in parts {
        let len = part.len() as u64;
        for byte in len.to_le_bytes().iter().chain(part.iter()) {
            state ^= u64::from(*byte);
            state = state.wrapping_mul(PRIME);
        }
    }
    state
}
