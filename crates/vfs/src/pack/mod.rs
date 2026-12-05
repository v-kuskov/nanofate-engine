//! DCPK pack support.

mod format;
mod source;
mod writer;

pub use source::PackageSource;
pub use writer::{Compression, PackOptions, PackWriter};

pub use format::{MAX_ALIGNMENT, MAX_ZSTD_CHUNK, MIN_ZSTD_CHUNK};

/// Metadata reported by a package source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PackMetadata {
    /// The wire format version.
    pub format_version: u16,
    /// The content or build version.
    pub pack_version: u32,
    /// The number of entries.
    pub entry_count: u32,
    /// The number of chunks.
    pub chunk_count: u32,
}
