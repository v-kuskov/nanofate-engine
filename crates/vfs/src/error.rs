//! The concrete reasons a VFS call reports through an [`std::io::Error`].
//!
//! Two failures carry a concrete reason: an invalid virtual path carries a
//! [`PathError`](crate::PathError), and a corrupt pack carries a [`PackError`]. This module holds
//! the second reason and its conversion into [`std::io::Error`]. Every other failure is a plain
//! [`std::io::ErrorKind`].

use std::io;

use thiserror::Error;

/// A reason a pack is not valid.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PackError {
    /// The pack magic is wrong.
    #[error("bad pack magic")]
    BadMagic,
    /// The pack format version is not supported.
    #[error("unsupported pack format version {0}")]
    UnsupportedVersion(u16),
    /// The pack header is invalid.
    #[error("bad pack header")]
    BadHeader,
    /// The index is outside the pack.
    #[error("pack index is outside the file")]
    IndexOutOfBounds,
    /// The index paths are not strictly ascending.
    #[error("pack paths are not strictly ascending")]
    UnsortedPaths,
    /// A pack path is invalid.
    #[error("pack path is invalid")]
    InvalidPath,
    /// A pack field cannot be decoded.
    #[error("pack field cannot be decoded: {0}")]
    Decode(String),
    /// A pack value is too large.
    #[error("pack value is too large")]
    TooLarge,
}

impl From<PackError> for io::Error {
    fn from(error: PackError) -> Self {
        io::Error::new(io::ErrorKind::InvalidData, error)
    }
}

/// Returns the error that a missing file or a missing mount point reports.
pub(crate) fn not_found() -> io::Error {
    io::ErrorKind::NotFound.into()
}
