// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of the Executor seam.
//!
//! An explicit allowance: a failed Worker start is not tested. The operating
//! system must refuse a thread, and the crate exposes no seam to force it. The
//! constructor closes the shutdown channel and joins the started Workers before
//! it returns [`ExecutorError`](crate::ExecutorError).

use std::{
    collections::HashSet,
    future::Future,
    num::NonZeroUsize,
    pin::Pin,
    sync::{
        Arc, Barrier,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
};

use crate::{Executor, FallibleTask, Task};

/// More queued Tasks than one Worker runs before it observes the closed shutdown channel.
const QUEUED_TASKS: usize = 1_000;

fn threads(count: usize) -> NonZeroUsize {
    NonZeroUsize::new(count).expect("a nonzero thread count")
}

fn executor(count: usize) -> Executor {
    Executor::new(threads(count)).expect("an Executor starts")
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
    let (started_tx, started_rx) = mpsc::channel();
    let mut release_txs = Vec::new();
    let mut tasks = Vec::new();

    for _ in 0..4 {
        let (release_tx, release_rx) = mpsc::channel::<()>();
        release_txs.push(release_tx);
        let started_tx = started_tx.clone();
        tasks.push(executor.spawn(async move {
            started_tx.send(()).expect("the test receives the start");
            release_rx
                .recv_timeout(Duration::from_secs(5))
                .expect("the test releases the Task");
            1
        }));
    }

    for _ in 0..4 {
        started_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("the four Tasks did not all start");
    }

    for release_tx in release_txs {
        release_tx.send(()).expect("a Task is released");
    }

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
    let mut release_txs = Vec::new();
    let mut tasks = Vec::new();

    for _ in 0..2 {
        let (release_tx, release_rx) = mpsc::channel::<()>();
        release_txs.push(release_tx);
        let started_tx = started_tx.clone();

        tasks.push(io.spawn(async move {
            started_tx.send(()).expect("the test receives the start");
            release_rx
                .recv_timeout(Duration::from_secs(5))
                .expect("the test releases the Task");
        }));
    }

    for _ in 0..2 {
        started_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("a blocking Task started");
    }

    assert_eq!(compute.block_on(compute.spawn(async { 42 })), 42);

    for release_tx in release_txs {
        release_tx.send(()).expect("a Task is released");
    }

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
fn a_detached_task_runs_in_the_background() {
    let executor = executor(1);
    let (done_tx, done_rx) = mpsc::channel();

    executor
        .spawn(async move {
            done_tx.send(()).expect("the test receives the finish");
        })
        .detach();

    done_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the detached Task did not finish");
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> Option<String> {
    payload
        .downcast_ref::<&'static str>()
        .map(|message| (*message).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
}

#[test]
fn a_task_panic_reaches_the_awaiter_and_the_worker_survives() {
    let pool = executor(4);
    let driver = executor(2);
    let panicking = pool.spawn(async { panic!("the Task panics") });

    let result =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| driver.block_on(panicking)));

    assert_eq!(
        panic_message(&*result.expect_err("the panic did not reach the awaiter")).as_deref(),
        Some("the Task panics"),
    );

    let survivor = pool.spawn(async { 7 });

    assert_eq!(driver.block_on(survivor), 7);
}

#[test]
fn a_spawn_runs_on_a_worker() {
    let pool = executor(2);
    let driver = executor(1);
    let caller = thread::current().id();
    let task = pool.spawn(async { thread::current().id() });

    let worker = driver.block_on(task);

    assert_ne!(worker, caller);
}

#[test]
fn block_on_panics_on_a_worker() {
    let executor = Arc::new(executor(4));
    let (entered_tx, entered_rx) = mpsc::channel();
    let task = {
        let worker_executor = Arc::clone(&executor);
        executor.spawn(async move {
            entered_tx.send(()).expect("the test receives the start");
            worker_executor.block_on(async {})
        })
    };

    entered_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the Task started on a Worker");
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| executor.block_on(task)));

    assert_eq!(
        panic_message(&*result.expect_err("block_on did not panic on a Worker")).as_deref(),
        Some("block_on must not run on a Worker"),
    );
}

#[test]
fn block_on_panics_on_a_worker_of_another_executor() {
    let first = Arc::new(executor(1));
    let second = Arc::new(executor(1));
    let (entered_tx, entered_rx) = mpsc::channel();
    let task = {
        let worker_executor = Arc::clone(&second);
        first.spawn(async move {
            entered_tx.send(()).expect("the test receives the start");
            worker_executor.block_on(async {})
        })
    };

    entered_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the Task started on a Worker");
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| first.block_on(task)));

    assert_eq!(
        panic_message(&*result.expect_err("block_on did not panic on a Worker")).as_deref(),
        Some("block_on must not run on a Worker"),
    );
}

#[test]
fn block_on_polls_on_the_calling_thread() {
    let executor = executor(2);
    let caller = thread::current().id();
    let polled = executor.block_on(async { thread::current().id() });

    assert_eq!(polled, caller);
}

#[test]
fn a_fallible_task_returns_none_when_canceled() {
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

    let mut queue = Vec::new();
    for _ in 0..QUEUED_TASKS - 1 {
        queue.push(executor.spawn(async {}));
    }
    let queued = executor.spawn(async { 7 }).fallible();

    let releaser = thread::spawn(move || {
        thread::sleep(Duration::from_millis(50));
        release_tx.send(()).expect("the Task is released");
    });

    drop(executor);
    releaser.join().expect("the releaser finished");
    drop(queue);

    let driver = Executor::new(threads(1)).expect("an Executor starts");

    assert_eq!(driver.block_on(queued), None);
    drop(running);
}

#[test]
fn shutdown_waits_for_a_running_task() {
    let executor = executor(1);
    let (started_tx, started_rx) = mpsc::channel();
    let (finished_tx, finished_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel::<()>();

    executor
        .spawn(async move {
            started_tx.send(()).expect("the test receives the start");
            release_rx.recv().expect("the test releases the Task");
            finished_tx.send(()).expect("the test receives the finish");
        })
        .detach();

    started_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the running Task started");

    let releaser = thread::spawn(move || {
        thread::sleep(Duration::from_millis(50));
        release_tx.send(()).expect("the Task is released");
    });

    let dropper = thread::spawn(move || drop(executor));
    dropper.join().expect("Shutdown finished");

    assert!(
        finished_rx.try_recv().is_ok(),
        "Shutdown returned before the running Task finished"
    );

    releaser.join().expect("the releaser finished");
}

struct Executed {
    ran: Arc<AtomicUsize>,
    dropped: Arc<AtomicUsize>,
    completed: bool,
}

impl Drop for Executed {
    fn drop(&mut self) {
        let counter = if self.completed {
            &self.ran
        } else {
            &self.dropped
        };
        counter.fetch_add(1, Ordering::AcqRel);
    }
}

#[test]
fn shutdown_cancels_queued_tasks() {
    let executor = executor(1);
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel::<()>();
    let ran = Arc::new(AtomicUsize::new(0));
    let dropped = Arc::new(AtomicUsize::new(0));

    let running = executor.spawn(async move {
        started_tx.send(()).expect("the test receives the start");
        release_rx.recv().expect("the test releases the Task");
    });

    started_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the running Task started");

    for _ in 0..QUEUED_TASKS {
        let mut guard = Executed {
            ran: Arc::clone(&ran),
            dropped: Arc::clone(&dropped),
            completed: false,
        };
        executor
            .spawn(async move {
                guard.completed = true;
                drop(guard);
            })
            .detach();
    }

    let releaser = thread::spawn(move || {
        thread::sleep(Duration::from_millis(50));
        release_tx.send(()).expect("the Task is released");
    });

    drop(executor);
    releaser.join().expect("the releaser finished");

    let ran = ran.load(Ordering::Acquire);
    let dropped = dropped.load(Ordering::Acquire);

    assert!(ran < QUEUED_TASKS, "every queued Task ran before Shutdown");
    assert_eq!(
        ran + dropped,
        QUEUED_TASKS,
        "a queued Task neither ran nor dropped",
    );
    drop(running);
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

    let mut queue = Vec::new();
    for _ in 0..QUEUED_TASKS - 1 {
        queue.push(executor.spawn(async {}));
    }
    let queued = executor.spawn(async {});

    let releaser = thread::spawn(move || {
        thread::sleep(Duration::from_millis(50));
        release_tx.send(()).expect("the Task is released");
    });

    drop(executor);
    releaser.join().expect("the releaser finished");
    drop(queue);

    let driver = Executor::new(threads(1)).expect("an Executor starts");
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| driver.block_on(queued)));

    assert!(result.is_err(), "a canceled Task did not panic on await");
    drop(running);
}

struct BlockingPoll {
    entered: Option<mpsc::Sender<()>>,
    release: mpsc::Receiver<()>,
    finished: mpsc::Sender<()>,
    dropped: mpsc::Sender<()>,
}

impl Future for BlockingPoll {
    type Output = ();

    fn poll(self: Pin<&mut Self>, _context: &mut Context<'_>) -> Poll<()> {
        let this = self.get_mut();

        if let Some(entered) = this.entered.take() {
            let _ = entered.send(());
            let _ = this.release.recv();
            let _ = this.finished.send(());
        }

        Poll::Pending
    }
}

impl Drop for BlockingPoll {
    fn drop(&mut self) {
        let _ = self.dropped.send(());
    }
}

#[test]
fn dropping_a_task_does_not_interrupt_a_poll() {
    let executor = executor(1);
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let (finished_tx, finished_rx) = mpsc::channel();
    let (dropped_tx, dropped_rx) = mpsc::channel();

    let task = executor.spawn(BlockingPoll {
        entered: Some(entered_tx),
        release: release_rx,
        finished: finished_tx,
        dropped: dropped_tx,
    });

    entered_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the poll started");

    drop(task);
    release_tx.send(()).expect("the poll is released");

    finished_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the poll did not finish");
    dropped_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the future was not dropped");
}

struct Park {
    started: Option<mpsc::Sender<()>>,
    waker: Option<mpsc::Sender<Waker>>,
    dropped: mpsc::Sender<()>,
}

impl Future for Park {
    type Output = ();

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        let this = self.get_mut();

        if let Some(started) = this.started.take() {
            let _ = started.send(());
        }

        if let Some(waker) = this.waker.take() {
            let _ = waker.send(context.waker().clone());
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
        let (waker_tx, waker_rx) = mpsc::channel();
        let (dropped_tx, dropped_rx) = mpsc::channel();

        let task = executor.spawn(Park {
            started: Some(started_tx),
            waker: Some(waker_tx),
            dropped: dropped_tx,
        });

        started_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("the Task started");
        let waker = waker_rx
            .recv_timeout(Duration::from_secs(5))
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

fn worker_ids(executor: &Executor, count: usize) -> HashSet<thread::ThreadId> {
    let (started_tx, started_rx) = mpsc::channel();
    let mut release_txs = Vec::new();
    let mut tasks = Vec::new();

    for _ in 0..count {
        let (release_tx, release_rx) = mpsc::channel::<()>();
        release_txs.push(release_tx);
        let started_tx = started_tx.clone();

        tasks.push(executor.spawn(async move {
            let id = thread::current().id();
            started_tx.send(()).expect("the test receives the start");
            release_rx
                .recv_timeout(Duration::from_secs(5))
                .expect("the test releases the Task");
            id
        }));
    }

    for _ in 0..count {
        started_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("the workers did not all start");
    }

    for release_tx in release_txs {
        release_tx.send(()).expect("a Task is released");
    }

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

    let driver = Executor::new(threads(1)).expect("an Executor starts");
    driver.block_on(task);
}

#[test]
fn the_handles_are_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}

    assert_send_sync::<Executor>();
    assert_send_sync::<Task<()>>();
    assert_send_sync::<FallibleTask<()>>();
}
