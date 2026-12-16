// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    collections::HashSet,
    future::Future,
    num::NonZeroUsize,
    pin::Pin,
    sync::{
        Arc, Barrier,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc,
    },
    task::{Context, Poll, Waker},
    thread,
    time::{Duration, Instant},
};

use parking_lot::{Condvar, Mutex};

use crate::{Executor, FallibleTask, Scope, Task};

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

    let driver = Executor::new(threads(1)).expect("an Executor starts");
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
fn a_task_runs_on_a_worker() {
    let executor = executor(4);
    let caller = thread::current().id();
    let worker = executor.block_on(executor.spawn(async { thread::current().id() }));

    assert_ne!(worker, caller);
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

    let queued = executor.spawn(async { 7 }).fallible();

    let releaser = thread::spawn(move || {
        thread::sleep(Duration::from_millis(50));
        release_tx.send(()).expect("the Task is released");
    });

    drop(executor);
    releaser.join().expect("the releaser finished");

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

struct BorrowedDrop<'a> {
    _slot: &'a u32,
    drop_started: mpsc::Sender<()>,
    drop_release: mpsc::Receiver<()>,
}

impl Future for BorrowedDrop<'_> {
    type Output = ();

    fn poll(self: Pin<&mut Self>, _context: &mut Context<'_>) -> Poll<()> {
        Poll::Pending
    }
}

impl Drop for BorrowedDrop<'_> {
    fn drop(&mut self) {
        let _ = self.drop_started.send(());
        let _ = self.drop_release.recv();
    }
}

#[test]
fn a_canceled_scoped_task_drops_its_borrowed_future_before_the_scope_returns() {
    let executor = Arc::new(executor(1));
    let (spawned_tx, spawned_rx) = mpsc::channel();
    let (drop_started_tx, drop_started_rx) = mpsc::channel();
    let (drop_release_tx, drop_release_rx) = mpsc::channel::<()>();
    let (scope_returned_tx, scope_returned_rx) = mpsc::channel();

    let runner = {
        let executor = Arc::clone(&executor);
        thread::spawn(move || {
            let slot = 7u32;
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                executor.scope(|scope| {
                    scope.spawn(BorrowedDrop {
                        _slot: &slot,
                        drop_started: drop_started_tx,
                        drop_release: drop_release_rx,
                    });
                    let _ = spawned_tx.send(());
                    panic!("the scope cancels its Task");
                })
            }));
            assert!(result.is_err(), "the scope panic did not reach the caller");
            let _ = scope_returned_tx.send(());
        })
    };

    spawned_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the scoped Task spawned");
    drop_started_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the borrowed future did not drop");
    let returned = scope_returned_rx.recv_timeout(Duration::from_millis(100));

    let _ = drop_release_tx.send(());
    runner.join().expect("the scope runner finished");

    assert!(
        returned.is_err(),
        "the Scope returned while a borrowed future was still dropping",
    );
}

#[test]
fn a_scope_runs_every_task_before_it_returns() {
    let executor = executor(4);
    let gate = Arc::new(Gate::new());
    let ran = Arc::new(AtomicUsize::new(0));

    let releaser = {
        let gate = Arc::clone(&gate);
        thread::spawn(move || {
            let started = gate.wait_for(3);
            gate.release();
            started
        })
    };

    let outputs = executor.scope(|scope| {
        for _ in 0..3 {
            let gate = Arc::clone(&gate);
            let ran = Arc::clone(&ran);
            scope.spawn(async move {
                gate.arrive();
                ran.fetch_add(1, Ordering::AcqRel);
                7
            });
        }
    });

    assert!(
        releaser.join().expect("the releaser finished"),
        "the three Tasks did not all start"
    );
    assert_eq!(ran.load(Ordering::Acquire), 3);
    assert_eq!(outputs, vec![7, 7, 7]);
}

#[test]
fn a_scoped_task_borrows_caller_data() {
    let executor = executor(2);
    let mut values = vec![1u32, 2, 3];
    let mut sum = 0u32;

    executor.scope(|scope| {
        let values = &mut values;
        let sum = &mut sum;
        scope.spawn(async move {
            values.push(4);
            for value in values.iter() {
                *sum += *value;
            }
        });
    });

    assert_eq!(values, vec![1, 2, 3, 4]);
    assert_eq!(sum, 10);
}

#[test]
fn a_scope_returns_the_outputs_in_spawn_order() {
    let executor = executor(8);
    let (done_tx, done_rx) = mpsc::channel();
    let done_rx = Arc::new(Mutex::new(done_rx));

    let outputs = executor.scope(|scope| {
        let done_rx = Arc::clone(&done_rx);
        scope.spawn(async move {
            for _ in 0..7 {
                done_rx.lock().recv().expect("a Task finished");
            }

            0
        });

        for value in 1..8 {
            let done_tx = done_tx.clone();
            scope.spawn(async move {
                done_tx
                    .send(())
                    .expect("the first Task receives the signal");
                value
            });
        }
    });

    assert_eq!(outputs, (0..8).collect::<Vec<_>>());
}

#[test]
fn a_scoped_task_spawns_another_scoped_task() {
    let executor = executor(4);

    let mut outputs = executor.scope(|scope| {
        for value in 0..8 {
            scope.spawn(async move {
                scope.spawn(async move { value + 100 });
                value
            });
        }
    });

    outputs.sort();

    let mut expected: Vec<i32> = (0..8).collect();
    expected.extend(100..108);
    expected.sort();

    assert_eq!(outputs, expected);
}

#[test]
fn a_scope_finishes_inside_a_task_on_one_worker() {
    let executor = Arc::new(executor(1));

    let task = {
        let inner = Arc::clone(&executor);
        executor.spawn(async move {
            inner.scope(|scope| {
                for value in 0..4 {
                    scope.spawn(async move { value });
                }
            })
        })
    };

    assert_eq!(executor.block_on(task), vec![0, 1, 2, 3]);
}

#[test]
fn a_scoped_task_panic_reaches_the_scope_caller() {
    let executor = executor(2);
    let (dropped_tx, dropped_rx) = mpsc::channel();

    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        executor.scope(|scope| {
            scope.spawn(async { panic!("the scoped Task panics") });
            scope.spawn(Park {
                started: None,
                dropped: dropped_tx,
                waker: Arc::new(Mutex::new(None)),
            });
        })
    }));

    assert_eq!(
        panic_message(&*panicked.expect_err("the panic did not reach the caller")).as_deref(),
        Some("the scoped Task panics"),
    );
    dropped_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the parked future was not dropped");

    let both = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        executor.scope(|scope| {
            scope.spawn(async {
                panic!("the first scoped panic");
            });
            scope.spawn(async {
                panic!("the second scoped panic");
            });
        })
    }));

    let message = panic_message(&*both.expect_err("neither panic reached the caller"));

    assert!(
        message.as_deref() == Some("the first scoped panic")
            || message.as_deref() == Some("the second scoped panic"),
        "the caller received {message:?}"
    );
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> Option<String> {
    payload
        .downcast_ref::<&'static str>()
        .map(|message| (*message).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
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

    let driver = Executor::new(threads(1)).expect("an Executor starts");
    driver.block_on(task);
}

#[test]
fn the_handles_are_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}

    assert_send_sync::<Executor>();
    assert_send_sync::<Task<()>>();
    assert_send_sync::<FallibleTask<()>>();
    assert_send_sync::<Scope<'static, 'static, ()>>();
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
        *this.waker.lock() = Some(context.waker().clone());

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

        let waker = waker.lock().take().expect("the Task stored a waker");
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

fn holds_worker(entered: mpsc::Sender<()>, release: mpsc::Receiver<()>) -> BlockingPoll {
    let (finished, _) = mpsc::channel();
    let (dropped, _) = mpsc::channel();

    BlockingPoll {
        entered: Some(entered),
        release,
        finished,
        dropped,
    }
}

struct CountDrop(Arc<AtomicUsize>);

impl Drop for CountDrop {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::AcqRel);
    }
}

struct NeverPolled(mpsc::Sender<()>);

impl Future for NeverPolled {
    type Output = ();

    fn poll(self: Pin<&mut Self>, _context: &mut Context<'_>) -> Poll<()> {
        Poll::Pending
    }
}

impl Drop for NeverPolled {
    fn drop(&mut self) {
        let _ = self.0.send(());
    }
}

#[test]
fn shutdown_drops_queued_tasks_that_a_worker_never_polled() {
    let executor = executor(2);
    let (first_entered_tx, first_entered_rx) = mpsc::channel();
    let (first_release_tx, first_release_rx) = mpsc::channel::<()>();
    let (second_entered_tx, second_entered_rx) = mpsc::channel();
    let (second_release_tx, second_release_rx) = mpsc::channel::<()>();
    let (stolen_entered_tx, stolen_entered_rx) = mpsc::channel();
    let (stolen_release_tx, stolen_release_rx) = mpsc::channel::<()>();
    let dropped = Arc::new(AtomicUsize::new(0));

    executor
        .spawn(holds_worker(first_entered_tx, first_release_rx))
        .detach();
    first_entered_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the first Task holds its Worker");

    executor
        .spawn(holds_worker(second_entered_tx, second_release_rx))
        .detach();
    second_entered_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the second Task holds its Worker");

    executor
        .spawn(holds_worker(stolen_entered_tx, stolen_release_rx))
        .detach();

    for _ in 0..8 {
        let dropped = Arc::clone(&dropped);
        let guard = CountDrop(dropped);
        executor
            .spawn(async move {
                let _guard = guard;
            })
            .detach();
    }

    let _ = second_release_tx.send(());
    stolen_entered_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("a Worker takes the queued Tasks");

    let (probe_dropped_tx, probe_dropped_rx) = mpsc::channel();
    executor.spawn(NeverPolled(probe_dropped_tx)).detach();
    let dropper = thread::spawn(move || drop(executor));

    probe_dropped_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("Shutdown did not drop the queued probe");

    let _ = first_release_tx.send(());
    let _ = stolen_release_tx.send(());
    dropper.join().expect("Shutdown finished");

    assert_eq!(
        dropped.load(Ordering::Acquire),
        8,
        "Shutdown did not drop the queued Tasks that no Worker polled",
    );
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
        let mut started = self.started.lock();

        *started += 1;
        self.condvar.notify_all();

        while !self.released.load(Ordering::Acquire) {
            self.condvar.wait(&mut started);
        }
    }

    fn wait_for(&self, expected: usize) -> bool {
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut started = self.started.lock();

        while *started < expected {
            let now = Instant::now();
            if now >= deadline {
                break;
            }

            let timeout = self.condvar.wait_for(&mut started, deadline - now);

            if timeout.timed_out() {
                break;
            }
        }

        *started == expected
    }

    fn release(&self) {
        let _started = self.started.lock();
        self.released.store(true, Ordering::Release);
        self.condvar.notify_all();
    }
}
