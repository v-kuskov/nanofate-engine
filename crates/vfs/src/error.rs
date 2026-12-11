// SPDX-License-Identifier: GPL-3.0-or-later

//! The errors that the VFS raises itself.
//!
//! An invalid virtual path carries a [`PathError`](crate::PathError). Every other failure is a
//! plain [`std::io::ErrorKind`].

use std::io;

/// Returns the error that a missing file or a missing mount point reports.
pub(crate) fn not_found() -> io::Error {
    io::ErrorKind::NotFound.into()
}
