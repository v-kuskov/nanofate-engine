//! A virtual file system with directory, memory, and DCPK pack sources.
//!
//! The VFS resolves an absolute [`VfsPath`] through an ordered mount table. A source can be a
//! physical directory, an in-memory map, or a memory-mapped DCPK pack. Every operation blocks the
//! calling thread and returns [`std::io::Result`]. An invalid virtual path carries a [`PathError`]
//! and a corrupt pack carries a [`PackError`]; every other failure is an [`std::io::ErrorKind`].
//!
//! # Example
//!
//! ```
//! use std::sync::Arc;
//!
//! use vfs::{MemorySource, Mount, Vfs, VfsPath};
//!
//! let source = Arc::new(MemorySource::new());
//! source.insert("hello.txt", "hello").unwrap();
//!
//! let mut builder = Vfs::builder();
//! builder
//!     .mount(Mount {
//!         point: vfs::MountPoint::new("/res").unwrap(),
//!         source,
//!         priority: 0,
//!         writable: false,
//!     })
//!     .unwrap();
//! let vfs = builder.build();
//!
//! let data = vfs.load(&VfsPath::new("/res/hello.txt").unwrap()).unwrap();
//! assert_eq!(&data[..], b"hello");
//! ```
#![warn(missing_docs)]

#[cfg(feature = "config")]
pub mod config;
pub mod error;
mod mount;
pub mod pack;
pub mod path;
pub mod source;
mod vfs;

pub use error::PackError;
pub use mount::Mount;
pub use pack::{Compression, PackMetadata, PackWriter, PackageSource};
pub use path::{MAX_PATH, MountPoint, PathError, RelPath, VfsPath};
pub use source::{DirEntry, DirSource, MemorySource, Source};
pub use vfs::{Vfs, VfsBuilder};
