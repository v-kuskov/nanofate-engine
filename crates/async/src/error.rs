// SPDX-License-Identifier: GPL-3.0-or-later

use std::io;

use thiserror::Error;

/// A reason an Executor could not start.
#[derive(Debug, Error)]
pub enum ExecutorError {
    /// The operating system did not start a Worker thread.
    #[error("the operating system did not start a Worker: {0}")]
    SpawnWorker(#[source] io::Error),
}
