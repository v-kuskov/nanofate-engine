// SPDX-License-Identifier: GPL-3.0-or-later

use std::cell::Cell;

thread_local! {
    static WORKER: Cell<bool> = const { Cell::new(false) };
}

pub(crate) fn enter_worker() {
    WORKER.with(|worker| worker.set(true));
}

pub(crate) fn is_worker() -> bool {
    WORKER.with(Cell::get)
}
