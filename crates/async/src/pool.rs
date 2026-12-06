use std::{
    future::Future,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
};

use async_task::{Builder, Runnable, Task};
use crossbeam_deque::{Injector, Steal, Stealer, Worker};

use crate::block_on::enter_worker;

pub(crate) struct Shared {
    injector: Injector<Runnable>,
    stealers: Vec<Stealer<Runnable>>,
    stopped: AtomicBool,
    gate: Mutex<()>,
    notifier: Notifier,
    progress: Mutex<u64>,
    progress_condvar: Condvar,
    scopes: AtomicUsize,
}

impl Shared {
    pub(crate) fn new(stealers: Vec<Stealer<Runnable>>) -> Self {
        let workers = stealers.len();

        Self {
            injector: Injector::new(),
            stealers,
            stopped: AtomicBool::new(false),
            gate: Mutex::new(()),
            notifier: Notifier::new(workers),
            progress: Mutex::new(0),
            progress_condvar: Condvar::new(),
            scopes: AtomicUsize::new(0),
        }
    }

    pub(crate) fn spawn<F>(self: &Arc<Self>, future: F) -> Task<F::Output>
    where
        F: Future + Send + 'static,
        F::Output: Send + 'static,
    {
        let shared = Arc::clone(self);
        let (runnable, task) = Builder::new()
            .propagate_panic(true)
            .spawn(move |_| future, move |runnable| shared.schedule(runnable));
        runnable.schedule();

        task
    }

    pub(crate) fn schedule(&self, runnable: Runnable) {
        let queued = {
            let _gate = self.gate.lock().unwrap_or_else(|error| error.into_inner());

            if self.is_stopped() {
                false
            } else {
                self.injector.push(runnable);
                true
            }
        };

        if queued {
            self.notifier.notify_one();

            if self.scopes.load(Ordering::SeqCst) != 0 {
                self.advance();
            }
        }
    }

    pub(crate) fn stop(&self) {
        {
            let _gate = self.gate.lock().unwrap_or_else(|error| error.into_inner());
            self.stopped.store(true, Ordering::Release);
        }

        self.notifier.wake_all();
    }

    pub(crate) fn drain(&self) {
        loop {
            match self.injector.steal() {
                Steal::Success(runnable) => drop(runnable),
                Steal::Empty => break,
                Steal::Retry => continue,
            }
        }
    }

    fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::Acquire)
    }

    pub(crate) fn begin_scope(&self) {
        self.scopes.fetch_add(1, Ordering::SeqCst);
    }

    pub(crate) fn end_scope(&self) {
        self.scopes.fetch_sub(1, Ordering::SeqCst);
    }

    pub(crate) fn progress(&self) -> u64 {
        *self
            .progress
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }

    pub(crate) fn advance(&self) {
        let mut progress = self
            .progress
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        *progress = progress.wrapping_add(1);
        drop(progress);
        self.progress_condvar.notify_all();
    }

    pub(crate) fn wait_for_progress(&self, seen: u64) {
        let mut progress = self
            .progress
            .lock()
            .unwrap_or_else(|error| error.into_inner());

        while *progress == seen {
            progress = self
                .progress_condvar
                .wait(progress)
                .unwrap_or_else(|error| error.into_inner());
        }
    }
}

struct Notifier {
    permits: Mutex<usize>,
    condvar: Condvar,
    workers: usize,
}

impl Notifier {
    fn new(workers: usize) -> Self {
        Self {
            permits: Mutex::new(0),
            condvar: Condvar::new(),
            workers,
        }
    }

    fn notify_one(&self) {
        let mut permits = self
            .permits
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        *permits = (*permits + 1).min(self.workers);
        drop(permits);
        self.condvar.notify_one();
    }

    fn wake_all(&self) {
        let mut permits = self
            .permits
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        *permits = self.workers;
        drop(permits);
        self.condvar.notify_all();
    }

    fn wait(&self) {
        let mut permits = self
            .permits
            .lock()
            .unwrap_or_else(|error| error.into_inner());

        while *permits == 0 {
            permits = self
                .condvar
                .wait(permits)
                .unwrap_or_else(|error| error.into_inner());
        }

        *permits -= 1;
    }
}

pub(crate) fn spawn_worker(
    shared: Arc<Shared>,
    index: usize,
    local: Worker<Runnable>,
) -> std::io::Result<thread::JoinHandle<()>> {
    thread::Builder::new()
        .name(format!("async:{index}"))
        .spawn(move || run_worker(shared, index, local))
}

fn run_worker(shared: Arc<Shared>, index: usize, local: Worker<Runnable>) {
    enter_worker();

    while !shared.is_stopped() {
        if let Some(runnable) = find_task(Some(&local), &shared, index) {
            let _ = std::panic::catch_unwind(|| runnable.run());
        } else {
            shared.notifier.wait();
        }
    }
}

pub(crate) fn find_task(
    local: Option<&Worker<Runnable>>,
    shared: &Shared,
    index: usize,
) -> Option<Runnable> {
    local.and_then(|local| local.pop()).or_else(|| {
        std::iter::repeat_with(|| {
            let stolen = match local {
                Some(local) => shared.injector.steal_batch_and_pop(local),
                None => shared.injector.steal(),
            };

            stolen.or_else(|| {
                shared
                    .stealers
                    .iter()
                    .enumerate()
                    .filter(|(stealer, _)| *stealer != index)
                    .map(|(_, stealer)| stealer.steal())
                    .collect()
            })
        })
        .find(|steal| !steal.is_retry())
        .and_then(|steal| steal.success())
    })
}
