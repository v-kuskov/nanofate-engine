// SPDX-License-Identifier: GPL-3.0-or-later

//! A virtual file system with directory and memory sources.
//!
//! The VFS resolves an absolute [`VfsPath`] through an ordered mount table. A source can be a
//! physical directory or an in-memory map. [`Vfs::builder`] serves the user's data directory at
//! `/user` and the user's cache directory at `/cache`; the caller mounts every other point. Every
//! operation blocks the calling thread and returns [`std::io::Result`]. An invalid virtual path
//! carries a [`PathError`]; every other failure is an [`std::io::ErrorKind`]. A
//! [`Vfs::watch`] hands a caller the changes that the operating system reports below a directory,
//! so a tool that watches the project reaches the disk through the VFS alone.
//!
//! # Example
//!
//! ```
//! use std::sync::Arc;
//!
//! use vfs::{MemorySource, Mount, MountPoint, Vfs, VfsPath};
//!
//! let source = Arc::new(MemorySource::new());
//! source.insert("hello.txt", "hello").unwrap();
//!
//! let mut builder = Vfs::builder("acme", "game").unwrap();
//! builder
//!     .mount(Mount {
//!         point: MountPoint::new("/res").unwrap(),
//!         sources: vec![source],
//!     });
//! let vfs = builder.build();
//!
//! let data = vfs.load(&VfsPath::new("/res/hello.txt").unwrap()).unwrap();
//! assert_eq!(&data[..], b"hello");
//! ```
#![warn(missing_docs)]

pub mod error;
mod mount;
pub mod path;
pub mod source;
mod vfs;
mod watch;

pub use mount::Mount;
pub use path::{MAX_PATH, MountPoint, PathError, RelPath, VfsPath};
pub use source::{DirEntry, DirSource, MemorySource, Source};
pub use vfs::{Vfs, VfsBuilder};
pub use watch::Watch;
