use std::{
    fmt,
    future::Future,
    num::NonZeroUsize,
    sync::Arc,
    thread::{self, JoinHandle},
};

use async_task::Task;
use crossbeam_deque::{Stealer, Worker};

use crate::{
    block_on::block_on,
    pool::{self, Shared},
};

/// An independent thread pool for async tasks.
///
/// Each Executor owns its own worker threads. Two Executors share no state. Create one Executor for
/// each kind of work, so a blocking Task cannot hold the workers of another kind of work.
///
/// Dropping the Executor stops its thread pool. It waits for running Tasks, drops queued Tasks, and
/// joins every worker. If the last owner is dropped on one of its own workers, that worker is not
/// joined; it exits after the current Task returns. A queued Task that the Executor drops is
/// canceled. A Task that is waiting on an external waker is not in a queue; drop its
/// [`Task`](crate::Task) handle to cancel it.
pub struct Executor {
    shared: Arc<Shared>,
    workers: Vec<JoinHandle<()>>,
}

impl Executor {
    /// Creates an Executor with `threads` worker threads.
    ///
    /// # Panics
    ///
    /// Panics if a worker thread cannot start.
    pub fn new(threads: NonZeroUsize) -> Self {
        let mut locals = Vec::with_capacity(threads.get());
        let mut stealers: Vec<Stealer<_>> = Vec::with_capacity(threads.get());

        for _ in 0..threads.get() {
            let worker = Worker::new_fifo();
            stealers.push(worker.stealer());
            locals.push(worker);
        }

        let shared = Arc::new(Shared::new(stealers));
        let mut workers = Vec::with_capacity(threads.get());

        for (index, local) in locals.into_iter().enumerate() {
            match pool::spawn_worker(Arc::clone(&shared), index, local) {
                Ok(worker) => workers.push(worker),
                Err(error) => {
                    shared.stop();
                    for worker in workers {
                        let _ = worker.join();
                    }
                    panic!("failed to spawn a worker thread: {error}");
                }
            }
        }

        Self { shared, workers }
    }

    /// Spawns `future` on this Executor.
    ///
    /// The Task runs on one of the worker threads. The call returns before the Task starts. The
    /// returned [`Task`] gives the output and controls the Task: drop it to cancel the Task, or call
    /// [`Task::detach`] to let it run in the background.
    pub fn spawn<F>(&self, future: F) -> Task<F::Output>
    where
        F: Future + Send + 'static,
        F::Output: Send + 'static,
    {
        self.shared.spawn(future)
    }

    /// Spawns `task` on this Executor as blocking work.
    ///
    /// The closure holds one worker until it returns. Use an Executor that is dedicated to blocking
    /// work, so the closure cannot hold the workers of another Executor.
    pub fn spawn_blocking<F, T>(&self, task: F) -> Task<T>
    where
        F: FnOnce() -> T + Send + 'static,
        T: Send + 'static,
    {
        self.spawn(async move { task() })
    }

    /// Drives `future` to completion on the calling thread.
    ///
    /// This method does not use the worker threads. It polls the future and parks the calling thread
    /// when the future is pending. The future can await Tasks that run on this Executor or on another
    /// Executor.
    ///
    /// # Panics
    ///
    /// Panics if the calling thread is a worker of any Executor.
    pub fn block_on<F: Future>(&self, future: F) -> F::Output {
        block_on(future)
    }
}

impl fmt::Debug for Executor {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Executor")
            .field("threads", &self.workers.len())
            .finish_non_exhaustive()
    }
}

impl Drop for Executor {
    fn drop(&mut self) {
        self.shared.stop();

        let current = thread::current().id();
        for worker in self.workers.drain(..) {
            if worker.thread().id() == current {
                continue;
            }

            let _ = worker.join();
        }

        self.shared.drain();
    }
}
