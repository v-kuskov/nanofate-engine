// SPDX-License-Identifier: GPL-3.0-or-later

//! A thread-pool executor for async tasks.
//!
//! An [`Executor`] owns one Thread Pool. Create one Executor for each kind of work. For example,
//! create one Executor for file loading and one for pipeline compilation. Two Executors share no
//! Workers. There is no global executor and no global spawn function.
//!
//! # Example
//!
//! ```
//! use std::num::NonZeroUsize;
//!
//! use async_pool::Executor;
//!
//! let io = Executor::new(NonZeroUsize::new(2).unwrap()).expect("an Executor starts");
//! let compute = Executor::new(NonZeroUsize::new(4).unwrap()).expect("an Executor starts");
//!
//! let bytes = io.spawn(async { 20 });
//! let pipeline = compute.spawn(async { 22 });
//! let result = compute.block_on(async move { bytes.await + pipeline.await });
//!
//! assert_eq!(result, 42);
//! ```
//!
//! # Task
//!
//! A [`Spawn`](Executor::spawn) hands a future to the Executor and returns a [`Task`]. The Task
//! gives the output on await, cancels when its handle drops, and can detach to run in the
//! background. [`Task::fallible`] gives a [`FallibleTask`], which returns `None` when the Task
//! is canceled instead of a panic.
//!
//! # Shutdown
//!
//! Dropping an [`Executor`] stops its Thread Pool. No new Spawn enters after Shutdown starts. The
//! Shutdown wakes every Worker, waits for the running Tasks, drops the queued Tasks, and joins
//! every Worker. A queued Task that the Executor drops is canceled. A Task that is waiting on an
//! external waker is not in a queue, so the Executor does not cancel it at Shutdown; drop its
//! [`Task`] handle to cancel it. Awaiting a canceled [`Task`] panics; use [`Task::fallible`] to
//! get `None` instead. If the last owner drops on one of its own Workers, that Worker is not
//! joined; it exits after the current Task returns.
//!
//! # Panics
//!
//! The crate panics on a programmer error: [`Executor::block_on`] on a Worker thread. A panic in a
//! Task is stored and resumed at the await point, on the thread that awaits it, so a caller of
//! [`Executor::block_on`] can catch it. A Task that nobody awaits loses its panic.
#![warn(missing_docs)]

mod block_on;
mod error;
mod executor;

#[cfg(test)]
mod tests;

pub use async_executor::{FallibleTask, Task};
pub use error::ExecutorError;
pub use executor::Executor;
