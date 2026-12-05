//! VFS and pack errors.

use std::{io, sync::Arc};

use thiserror::Error;

use crate::path::PathError;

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
    /// The index hash does not match.
    #[error("pack index hash does not match")]
    BadIndexHash,
    /// The index paths are not strictly ascending.
    #[error("pack paths are not strictly ascending")]
    UnsortedPaths,
    /// A pack path is invalid.
    #[error("pack path is invalid")]
    InvalidPath,
    /// A chunk is invalid.
    #[error("pack chunk is invalid")]
    InvalidChunk,
    /// A chunk checksum does not match.
    #[error("pack chunk checksum does not match")]
    ChecksumMismatch,
    /// A compression method is not supported.
    #[error("unsupported compression method {0}")]
    UnsupportedMethod(u8),
    /// A pack field cannot be decoded.
    #[error("pack field cannot be decoded: {0}")]
    Decode(String),
    /// A pack value is too large.
    #[error("pack value is too large")]
    TooLarge,
}

/// An error from a VFS operation.
#[derive(Debug, Error)]
pub enum VfsError {
    /// A path is invalid.
    #[error(transparent)]
    InvalidPath(#[from] PathError),
    /// No mount supplied the path.
    #[error("path not found")]
    NotFound,
    /// The path names a file where a directory is required.
    #[error("path is not a directory")]
    NotADirectory,
    /// The path names a directory where a file is required.
    #[error("path is a directory")]
    IsADirectory,
    /// The selected mount is read-only.
    #[error("path is read-only")]
    ReadOnly,
    /// A range is outside the file.
    #[error("range is outside the file")]
    OutOfRange,
    /// The path already exists.
    #[error("path already exists")]
    AlreadyExists,
    /// A pack is corrupt.
    #[error("corrupt pack {pack}: {reason}")]
    CorruptPack {
        /// The pack name.
        pack: Arc<str>,
        /// The reason the pack is corrupt.
        reason: PackError,
    },
    /// A compression method is not supported.
    #[error("unsupported compression method {method}")]
    UnsupportedCompression {
        /// The method identifier.
        method: u8,
    },
    /// The configuration is invalid.
    #[error("invalid VFS configuration: {0}")]
    Config(String),
    /// An IO operation failed.
    #[error(transparent)]
    Io(#[from] io::Error),
}

impl VfsError {
    /// Creates a corrupt-pack error for `pack`.
    pub fn corrupt(pack: impl Into<Arc<str>>, reason: PackError) -> Self {
        Self::CorruptPack {
            pack: pack.into(),
            reason,
        }
    }
}
