// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    cell::Cell,
    future::Future,
    sync::Arc,
    task::{Context, Poll, Wake, Waker},
    thread,
};

thread_local! {
    static WORKER: Cell<bool> = const { Cell::new(false) };
}

pub(crate) fn enter_worker() {
    WORKER.with(|worker| worker.set(true));
}

pub(crate) fn is_worker() -> bool {
    WORKER.with(Cell::get)
}

pub(crate) fn block_on<F: Future>(future: F) -> F::Output {
    assert!(
        !is_worker(),
        "block_on must not run on a Thread Pool worker"
    );

    let mut future = std::pin::pin!(future);
    let waker = Waker::from(Arc::new(ThreadWaker(thread::current())));
    let mut context = Context::from_waker(&waker);

    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut context) {
            return output;
        }

        thread::park();
    }
}

struct ThreadWaker(thread::Thread);

impl Wake for ThreadWaker {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.0.unpark();
    }
}
