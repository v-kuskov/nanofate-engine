//! A virtual file system with directory, memory, and DCPK pack sources.
//!
//! The VFS resolves an absolute [`VfsPath`] through an ordered mount table. A source can be a
//! physical directory, an in-memory map, or a memory-mapped DCPK pack. Reads run on a caller-owned
//! [`Executor`](async_pool::Executor), so the VFS does not create a global thread pool.
//!
//! A caller that has no executor to await on uses the synchronous methods instead. They run the
//! source operation on the calling thread and hold it until the source returns.
//!
//! # Example
//!
//! ```
//! use std::{num::NonZeroUsize, sync::Arc};
//!
//! use async_pool::Executor;
//! use vfs::{MemorySource, Mount, Vfs, VfsPath};
//!
//! let source = Arc::new(MemorySource::new());
//! source.insert("hello.txt", "hello").unwrap();
//!
//! let io = Executor::new(NonZeroUsize::new(2).unwrap());
//! let driver = Executor::new(NonZeroUsize::new(1).unwrap());
//! let mut builder = Vfs::builder(io);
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
//! let data = driver.block_on(vfs.load(&VfsPath::new("/res/hello.txt").unwrap())).unwrap();
//! assert_eq!(&data[..], b"hello");
//!
//! let data = vfs.load_sync(&VfsPath::new("/res/hello.txt").unwrap()).unwrap();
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

pub use error::{PackError, VfsError};
pub use mount::Mount;
pub use pack::{Compression, PackMetadata, PackWriter, PackageSource};
pub use path::{MAX_PATH, MountPoint, PathError, RelPath, VfsPath};
pub use source::{DirEntry, DirSource, MemorySource, Metadata, Source};
pub use vfs::{Vfs, VfsBuilder};
