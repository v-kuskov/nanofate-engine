use std::{
    collections::HashSet,
    future::Future,
    num::NonZeroUsize,
    pin::Pin,
    sync::{
        Arc, Barrier, Condvar, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    task::{Context, Poll, Waker},
    thread,
    time::{Duration, Instant},
};

use crate::{Executor, Task};

fn threads(count: usize) -> NonZeroUsize {
    NonZeroUsize::new(count).expect("a nonzero thread count")
}

fn executor(count: usize) -> Executor {
    Executor::new(threads(count))
}

#[test]
fn spawn_returns_the_task_output() {
    let executor = executor(4);
    let task = executor.spawn(async { 1 + 1 });

    assert_eq!(executor.block_on(task), 2);
}

#[test]
fn tasks_run_on_several_workers() {
    let executor = executor(4);
    let gate = Arc::new(Gate::new());

    let tasks: Vec<_> = (0..4)
        .map(|_| {
            let gate = Arc::clone(&gate);
            executor.spawn(async move {
                gate.arrive();
                1
            })
        })
        .collect();

    assert!(gate.wait_for(4), "the four Tasks did not all start");
    gate.release();

    let sum: usize = executor.block_on(async {
        let mut sum = 0;
        for task in tasks {
            sum += task.await;
        }
        sum
    });

    assert_eq!(sum, 4);
}

#[test]
fn a_task_can_await_another_task_on_the_same_executor() {
    let executor = Arc::new(executor(1));

    let outer = executor.spawn({
        let executor = Arc::clone(&executor);
        async move {
            let inner = executor.spawn(async { 21 });
            inner.await * 2
        }
    });

    assert_eq!(executor.block_on(outer), 42);
}

#[test]
fn tasks_on_different_executors_cross_await() {
    let io = executor(2);
    let compute = executor(4);

    let result = compute.block_on(async {
        let bytes = io.spawn(async { 20 });
        let pipeline = compute.spawn(async { 22 });
        bytes.await + pipeline.await
    });

    assert_eq!(result, 42);
}

#[test]
fn a_task_can_await_a_task_on_another_executor() {
    let io = Arc::new(executor(2));
    let compute = Arc::new(executor(2));

    let load = {
        let io = Arc::clone(&io);
        compute.spawn(async move {
            let bytes = io.spawn(async { 20 });
            bytes.await + 22
        })
    };

    assert_eq!(compute.block_on(load), 42);
}

#[test]
fn blocking_every_worker_of_one_executor_does_not_stop_another() {
    let io = executor(2);
    let compute = executor(4);
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel::<()>();
    let release_rx = Arc::new(Mutex::new(release_rx));

    let tasks: Vec<_> = (0..2)
        .map(|_| {
            let started_tx = started_tx.clone();
            let release_rx = Arc::clone(&release_rx);

            io.spawn(async move {
                started_tx.send(()).expect("the test receives the start");
                release_rx
                    .lock()
                    .expect("the release lock")
                    .recv()
                    .expect("the test releases the Task");
            })
        })
        .collect();

    for _ in 0..2 {
        started_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("a blocking Task started");
    }

    assert_eq!(compute.block_on(compute.spawn(async { 42 })), 42);

    release_tx.send(()).expect("the first Task is released");
    release_tx.send(()).expect("the second Task is released");

    io.block_on(async {
        for task in tasks {
            task.await;
        }
    });
}

#[test]
fn a_thousand_tasks_all_complete() {
    let executor = executor(4);

    let tasks: Vec<_> = (0..1_000usize)
        .map(|value| executor.spawn(async move { value }))
        .collect();

    let sum: usize = executor.block_on(async {
        let mut sum = 0;
        for task in tasks {
            sum += task.await;
        }
        sum
    });

    assert_eq!(sum, (0..1_000usize).sum());
}

#[test]
fn dropping_a_task_drops_its_future() {
    let executor = executor(4);
    let (started_tx, started_rx) = mpsc::channel();
    let (dropped_tx, dropped_rx) = mpsc::channel();

    let task = executor.spawn(async move {
        struct Guard(mpsc::Sender<()>);

        impl Drop for Guard {
            fn drop(&mut self) {
                let _ = self.0.send(());
            }
        }

        let _guard = Guard(dropped_tx);
        started_tx.send(()).expect("the test receives the start");
        std::future::pending::<()>().await;
    });

    started_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the Task started");
    drop(task);

    dropped_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the future dropped");
}

#[test]
fn a_task_panic_reaches_the_awaiter_and_the_worker_survives() {
    let executor = executor(4);
    let panicking = executor.spawn(async { panic!("the Task panics") });

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        executor.block_on(panicking)
    }));

    assert!(result.is_err());
    assert_eq!(executor.block_on(executor.spawn(async { 7 })), 7);
}

#[test]
fn block_on_panics_on_a_worker() {
    let executor = Arc::new(executor(4));
    let task = {
        let worker_executor = Arc::clone(&executor);
        executor.spawn(async move { worker_executor.block_on(async {}) })
    };

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| executor.block_on(task)));

    assert!(result.is_err());
}

#[test]
fn queued_tasks_are_canceled_at_shutdown() {
    let executor = executor(1);
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel::<()>();

    let running = executor.spawn(async move {
        started_tx.send(()).expect("the test receives the start");
        release_rx.recv().expect("the test releases the Task");
    });

    started_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the running Task started");

    let queued = executor.spawn(async {});

    let releaser = thread::spawn(move || {
        thread::sleep(Duration::from_millis(50));
        release_tx.send(()).expect("the Task is released");
    });

    drop(executor);
    releaser.join().expect("the releaser finished");

    let driver = Executor::new(threads(1));
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| driver.block_on(queued)));

    assert!(result.is_err());
    drop(running);
}

#[test]
fn dropping_a_task_after_shutdown_cancels_an_idle_task() {
    let executor = executor(1);
    let (started_tx, started_rx) = mpsc::channel();
    let (dropped_tx, dropped_rx) = mpsc::channel();

    let task = executor.spawn(async move {
        struct Guard(mpsc::Sender<()>);

        impl Drop for Guard {
            fn drop(&mut self) {
                let _ = self.0.send(());
            }
        }

        let _guard = Guard(dropped_tx);
        started_tx.send(()).expect("the test receives the start");
        std::future::pending::<()>().await;
    });

    started_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the idle Task started");

    drop(executor);

    assert!(
        dropped_rx.try_recv().is_err(),
        "the Executor does not find an idle Task"
    );

    drop(task);

    dropped_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the idle future dropped");
}

#[test]
fn spawn_blocking_runs_the_closure() {
    let executor = executor(2);
    let task = executor.spawn_blocking(|| 5);

    assert_eq!(executor.block_on(task), 5);
}

#[test]
fn a_task_runs_on_a_worker() {
    let executor = executor(4);
    let caller = thread::current().id();
    let worker = executor.block_on(executor.spawn(async { thread::current().id() }));

    assert_ne!(worker, caller);
}

fn worker_ids(executor: &Executor, count: usize) -> HashSet<thread::ThreadId> {
    let gate = Arc::new(Gate::new());
    let tasks: Vec<_> = (0..count)
        .map(|_| {
            let gate = Arc::clone(&gate);
            executor.spawn(async move {
                let id = thread::current().id();
                gate.arrive();
                id
            })
        })
        .collect();

    assert!(gate.wait_for(count), "the workers did not all start");
    gate.release();

    executor.block_on(async {
        let mut ids = HashSet::new();
        for task in tasks {
            ids.insert(task.await);
        }
        ids
    })
}

#[test]
fn two_executors_do_not_share_workers() {
    let first = executor(2);
    let second = executor(2);

    let first_ids = worker_ids(&first, 2);
    let second_ids = worker_ids(&second, 2);

    assert!(first_ids.is_disjoint(&second_ids));
}

#[test]
fn an_executor_can_be_dropped_on_its_own_worker() {
    let executor = Arc::new(executor(1));
    let task = {
        let worker_executor = Arc::clone(&executor);
        executor.spawn(async move {
            drop(worker_executor);
        })
    };

    drop(executor);

    let driver = Executor::new(threads(1));
    driver.block_on(task);
}

#[test]
fn the_handles_are_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}

    assert_send_sync::<Executor>();
    assert_send_sync::<Task<()>>();
}

struct Park {
    started: Option<mpsc::Sender<()>>,
    dropped: mpsc::Sender<()>,
    waker: Arc<Mutex<Option<Waker>>>,
}

impl Future for Park {
    type Output = ();

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        let this = self.get_mut();
        *this.waker.lock().expect("the waker lock") = Some(context.waker().clone());

        if let Some(started) = this.started.take() {
            started.send(()).expect("the test receives the start");
        }

        Poll::Pending
    }
}

impl Drop for Park {
    fn drop(&mut self) {
        let _ = self.dropped.send(());
    }
}

#[test]
fn shutdown_cancels_a_task_that_is_woken_concurrently() {
    for _ in 0..32 {
        let executor = executor(1);
        let (started_tx, started_rx) = mpsc::channel();
        let (dropped_tx, dropped_rx) = mpsc::channel();
        let waker = Arc::new(Mutex::new(None));

        let task = executor.spawn(Park {
            started: Some(started_tx),
            dropped: dropped_tx,
            waker: Arc::clone(&waker),
        });

        started_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("the Task started");

        let waker = waker
            .lock()
            .expect("the waker lock")
            .take()
            .expect("the Task stored a waker");
        let barrier = Arc::new(Barrier::new(2));
        let waker_thread = {
            let barrier = Arc::clone(&barrier);
            thread::spawn(move || {
                barrier.wait();
                waker.wake();
            })
        };

        barrier.wait();
        drop(executor);
        waker_thread.join().expect("the waker thread finished");
        drop(task);

        dropped_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("the Task future dropped");
    }
}

struct Gate {
    started: Mutex<usize>,
    condvar: Condvar,
    released: AtomicBool,
}

impl Gate {
    fn new() -> Self {
        Self {
            started: Mutex::new(0),
            condvar: Condvar::new(),
            released: AtomicBool::new(false),
        }
    }

    fn arrive(&self) {
        let mut started = self.started.lock().expect("the gate lock");

        *started += 1;
        self.condvar.notify_all();

        while !self.released.load(Ordering::Acquire) {
            started = self.condvar.wait(started).expect("the gate wait");
        }
    }

    fn wait_for(&self, expected: usize) -> bool {
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut started = self.started.lock().expect("the gate lock");

        while *started < expected {
            let now = Instant::now();
            if now >= deadline {
                break;
            }

            let (guard, timeout) = self
                .condvar
                .wait_timeout(started, deadline - now)
                .expect("the gate wait");
            started = guard;

            if timeout.timed_out() {
                break;
            }
        }

        *started == expected
    }

    fn release(&self) {
        let _started = self.started.lock().expect("the gate lock");
        self.released.store(true, Ordering::Release);
        self.condvar.notify_all();
    }
}
