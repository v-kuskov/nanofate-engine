// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    fmt,
    future::Future,
    num::NonZeroUsize,
    sync::Arc,
    thread::{self, JoinHandle},
};

use async_executor::{Executor as Inner, Task};

use crate::{
    ExecutorError,
    block_on::{enter_worker, is_worker},
};

/// An independent Thread Pool that runs Tasks.
///
/// Each Executor owns its own Thread Pool, and two Executors share no Worker. Create one Executor
/// for each kind of work. There is no global Executor and no global Spawn.
///
/// Dropping the Executor starts Shutdown: it stops new Spawns, wakes every Worker, waits for the
/// running Tasks, drops the queued Tasks, and joins every Worker. If the last owner drops on one of
/// its own Workers, that Worker is not joined; it exits after the current Task returns.
pub struct Executor {
    inner: Arc<Inner<'static>>,
    shutdown: async_channel::Sender<()>,
    workers: Vec<JoinHandle<()>>,
}

impl Executor {
    /// Creates an Executor with `workers` Workers.
    ///
    /// # Errors
    ///
    /// Returns an [`ExecutorError`] when the operating system does not start a Worker. Every
    /// Worker that started stops before this method returns the error.
    pub fn new(workers: NonZeroUsize) -> Result<Self, ExecutorError> {
        let inner = Arc::new(Inner::new());
        let (shutdown, shutdown_rx) = async_channel::unbounded::<()>();
        let mut handles = Vec::with_capacity(workers.get());

        for index in 0..workers.get() {
            let worker_executor = Arc::clone(&inner);
            let worker_shutdown = shutdown_rx.clone();
            let spawned = thread::Builder::new()
                .name(format!("async:{index}"))
                .spawn(move || {
                    enter_worker();
                    let _ =
                        futures_lite::future::block_on(worker_executor.run(worker_shutdown.recv()));
                });

            match spawned {
                Ok(handle) => handles.push(handle),
                Err(error) => {
                    shutdown.close();
                    for handle in handles {
                        let _ = handle.join();
                    }
                    return Err(ExecutorError::SpawnWorker(error));
                }
            }
        }

        drop(shutdown_rx);
        Ok(Self {
            inner,
            shutdown,
            workers: handles,
        })
    }

    /// Spawns `future` on this Executor.
    ///
    /// The call returns before the Task starts. The returned [`Task`] gives the output and
    /// controls the Task: drop it to cancel the Task, or call [`Task::detach`] to let it run in
    /// the background. Drop the [`Task::fallible`] handle to get `None` instead of a panic when
    /// the Task is canceled.
    pub fn spawn<F>(&self, future: F) -> Task<F::Output>
    where
        F: Future + Send + 'static,
        F::Output: Send + 'static,
    {
        self.inner.spawn(future)
    }

    /// Drives `future` to completion on the calling thread.
    ///
    /// The calling thread polls `future` and runs Tasks of this Executor while it waits, so the
    /// future can await Tasks from this Executor and from any other Executor.
    ///
    /// # Panics
    ///
    /// Panics if the calling thread is a Worker of any Executor.
    pub fn block_on<F: Future>(&self, future: F) -> F::Output {
        assert!(!is_worker(), "block_on must not run on a Worker");
        futures_lite::future::block_on(self.inner.run(future))
    }
}

impl fmt::Debug for Executor {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Executor")
            .field("workers", &self.workers.len())
            .finish_non_exhaustive()
    }
}

impl Drop for Executor {
    fn drop(&mut self) {
        self.shutdown.close();

        let current = thread::current().id();
        for worker in self.workers.drain(..) {
            if worker.thread().id() == current {
                continue;
            }

            let _ = worker.join();
        }
    }
}
