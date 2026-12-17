// SPDX-License-Identifier: GPL-3.0-or-later

//! Records whether the current thread is a Worker.
//!
//! The flag lets [`Executor::block_on`](crate::Executor::block_on) refuse to drive a future on a
//! Worker thread.

use std::sync::atomic::{AtomicBool, Ordering};

thread_local! {
    static WORKER: AtomicBool = const { AtomicBool::new(false) };
}

pub(crate) fn enter_worker() {
    WORKER.with(|worker| worker.store(true, Ordering::Relaxed));
}

pub(crate) fn is_worker() -> bool {
    WORKER.with(|worker| worker.load(Ordering::Relaxed))
}
