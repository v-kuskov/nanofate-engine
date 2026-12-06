//! DCPK pack support.

mod format;
mod source;
mod writer;

pub use format::{CHECKSUM_BLOCK, FORMAT_VERSION};
pub use source::PackageSource;
pub use writer::{Compression, PackWriter};

/// Metadata reported by a package source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PackMetadata {
    /// The wire format version.
    pub format_version: u16,
    /// The content or build version.
    pub pack_version: u32,
    /// The number of entries.
    pub entry_count: u32,
    /// The number of bytes in the data region.
    pub data_len: u64,
}
