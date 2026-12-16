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
//! # Blocking work
//!
//! An Executor polls futures on its Worker threads. A future that blocks holds one Worker. Put
//! blocking work on an Executor of its own, so it cannot hold the Workers of another Executor.
//!
//! # Scope
//!
//! [`Executor::scope`] runs Tasks that borrow the caller's data. The Scope returns after every Task
//! in it has finished, so the caller does not need an `Arc`.
//!
//! # Shutdown
//!
//! Dropping an [`Executor`] stops its Thread Pool. The Executor waits for running Tasks, drops
//! queued Tasks, and joins every Worker. If the last owner is dropped on one of its own Workers,
//! that Worker is not joined; it exits after the current Task returns. A queued Task that the
//! Executor drops is canceled. A Task that is waiting on an external waker is not in a queue, so the
//! Executor does not cancel it at shutdown; drop its [`Task`] handle to cancel it. Awaiting a
//! canceled [`Task`] panics; use `Task::fallible` to get `None` instead.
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
mod pool;
mod scope;

#[cfg(test)]
mod tests;

pub use async_task::{FallibleTask, Task};
pub use error::ExecutorError;
pub use executor::Executor;
pub use scope::Scope;
