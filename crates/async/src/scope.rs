// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    any::Any,
    fmt,
    future::Future,
    marker::PhantomData,
    panic::{AssertUnwindSafe, catch_unwind, resume_unwind},
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    task::{Context, Poll, Wake, Waker},
};

use async_task::{Builder, FallibleTask};
use parking_lot::{Mutex, MutexGuard};

use crate::{
    executor::Executor,
    pool::{self, Shared},
};

/// A span of work that runs Tasks over data that the caller borrows.
///
/// A Scope is created by [`Executor::scope`]. It runs the Tasks that are Spawned in it. It returns
/// after every one of them has finished or has been canceled. A Scoped Spawn returns no handle, so a
/// scoped Task cannot outlive the data that it borrows.
pub struct Scope<'scope, 'env: 'scope, T> {
    shared: &'scope Shared,
    state: &'scope ScopeState<T>,
    scope: PhantomData<&'scope mut &'scope ()>,
    env: PhantomData<&'env mut &'env ()>,
}

// Hand-written because `Shared` and the Task handles in `ScopeState` carry no `Debug`, and
// because a Scope prints nothing it holds: its fields are borrows of the driver's own state.
impl<T> fmt::Debug for Scope<'_, '_, T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Scope").finish_non_exhaustive()
    }
}

impl<'scope, 'env, T> Scope<'scope, 'env, T>
where
    T: Send + 'scope,
{
    /// Spawns `future` in this Scope.
    ///
    /// The future borrows the caller's data for the length of the Scope, so it does not need to be
    /// `'static`. Its output is part of the Scope's result. The call returns no handle: the Scope
    /// runs the Task and waits for it.
    #[expect(
        unsafe_code,
        reason = "the scope count holds the borrow, and the builder offers no checked form"
    )]
    pub fn spawn<F>(&self, future: F)
    where
        F: Future<Output = T> + Send + 'scope,
    {
        let shared = self.shared;
        let state = self.state;

        state.spawned.fetch_add(1, Ordering::AcqRel);
        let index = state.next.fetch_add(1, Ordering::Relaxed);
        let guard = ScopeGuard { shared, state };
        let scoped = Scoped {
            future,
            _guard: guard,
        };

        // SAFETY: `Scoped` holds the borrows of `'scope`, and its `future` field drops before its
        // `_guard` field. The driver returns only when `spawned` is zero, so every `Scoped` and
        // every borrow that it holds are gone before the Scope returns. The output is `T: 'env`,
        // so it cannot borrow `'scope` data.
        let (runnable, task) = unsafe {
            Builder::new()
                .propagate_panic(true)
                .spawn_unchecked(move |_| scoped, move |runnable| shared.schedule(runnable))
        };

        state.handles().push((index, task.fallible()));
        runnable.schedule();
    }
}

impl Executor {
    /// Runs `closure` with a Scope and returns the outputs of the Tasks that the Scope ran.
    ///
    /// The Scope gives the closure a [`Scope`] handle. A Task Spawned through that handle borrows
    /// the caller's data, so the caller does not need an `Arc`. This method does not return before
    /// every Task in the Scope has finished or has been canceled. The calling thread runs Tasks of
    /// this Executor while it waits, its own Tasks and other Tasks alike.
    ///
    /// The outputs are in Spawn order when every Scoped Spawn happens directly in the closure. A
    /// Scoped Spawn from inside a Task makes the order unspecified.
    ///
    /// # Panics
    ///
    /// This method re-raises the first panic that the Scope observes, and it re-raises a panic of
    /// `closure`. The Tasks that are still in the Scope are canceled, and their futures are dropped.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::num::NonZeroUsize;
    ///
    /// use async_pool::Executor;
    ///
    /// let executor = Executor::new(NonZeroUsize::new(2).unwrap()).expect("an Executor starts");
    /// let mut sum = 0;
    ///
    /// let outputs = executor.scope(|scope| {
    ///     let sum = &mut sum;
    ///     scope.spawn(async move {
    ///         *sum += 1;
    ///         21
    ///     });
    ///     scope.spawn(async { 22 });
    /// });
    ///
    /// assert_eq!(outputs, vec![21, 22]);
    /// assert_eq!(sum, 1);
    /// ```
    #[expect(
        unsafe_code,
        reason = "the lifetime of the borrowed scope follows the count, and no safe type states it"
    )]
    pub fn scope<'env, F, T>(&self, closure: F) -> Vec<T>
    where
        F: for<'scope> FnOnce(&'scope Scope<'scope, 'env, T>),
        T: Send + 'env,
    {
        let state = ScopeState::new();
        let scope = Scope {
            shared: self.shared(),
            state: &state,
            scope: PhantomData,
            env: PhantomData,
        };
        let _counted = ScopeCount::new(self.shared());

        // SAFETY: `closure` accepts any `'scope`, so it cannot keep this reference. The driver
        // returns only after every Task that the Scope spawns has ended, so `state` outlives every
        // use of it, and `Shared` outlives the Scope through the Executor's `Arc`.
        let borrowed: &'env Scope<'env, 'env, T> = unsafe { std::mem::transmute(&scope) };

        let mut panic = catch_unwind(AssertUnwindSafe(move || closure(borrowed))).err();
        let mut outputs = Vec::new();
        drive(Arc::clone(self.shared()), &state, &mut outputs, &mut panic);

        if let Some(payload) = panic {
            resume_unwind(payload);
        }

        outputs.sort_by_key(|(index, _)| *index);
        outputs.into_iter().map(|(_, output)| output).collect()
    }
}

struct ScopeState<T> {
    next: AtomicUsize,
    spawned: AtomicUsize,
    handles: Mutex<Vec<(usize, FallibleTask<T>)>>,
}

impl<T> ScopeState<T> {
    fn new() -> Self {
        Self {
            next: AtomicUsize::new(0),
            spawned: AtomicUsize::new(0),
            handles: Mutex::new(Vec::new()),
        }
    }

    fn handles(&self) -> MutexGuard<'_, Vec<(usize, FallibleTask<T>)>> {
        self.handles.lock()
    }
}

struct Scoped<'scope, F, T> {
    future: F,
    _guard: ScopeGuard<'scope, T>,
}

impl<F, T> Future for Scoped<'_, F, T>
where
    F: Future<Output = T>,
{
    type Output = T;

    #[expect(unsafe_code, reason = "the future field is pinned with the wrapper")]
    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<T> {
        // SAFETY: `Scoped` never moves `future`; pinning `Scoped` pins the field.
        let future = unsafe { self.map_unchecked_mut(|scoped| &mut scoped.future) };
        future.poll(context)
    }
}

struct ScopeGuard<'scope, T> {
    shared: &'scope Shared,
    state: &'scope ScopeState<T>,
}

impl<T> Drop for ScopeGuard<'_, T> {
    fn drop(&mut self) {
        self.state.spawned.fetch_sub(1, Ordering::AcqRel);
        self.shared.advance();
    }
}

struct ScopeCount<'scope>(&'scope Shared);

impl<'scope> ScopeCount<'scope> {
    fn new(shared: &'scope Shared) -> Self {
        shared.begin_scope();
        Self(shared)
    }
}

impl Drop for ScopeCount<'_> {
    fn drop(&mut self) {
        self.0.end_scope();
    }
}

fn drive<T>(
    shared: Arc<Shared>,
    state: &ScopeState<T>,
    outputs: &mut Vec<(usize, T)>,
    panic: &mut Option<Box<dyn Any + Send>>,
) {
    let waker = Waker::from(Arc::new(ProgressWaker(Arc::clone(&shared))));
    let mut context = Context::from_waker(&waker);
    let mut spare = Vec::new();

    loop {
        let seen = shared.progress();
        let mut handles = std::mem::take(&mut *state.handles());

        spare.clear();

        for (index, mut handle) in handles.drain(..) {
            let polled = catch_unwind(AssertUnwindSafe(|| {
                Pin::new(&mut handle).poll(&mut context)
            }));

            match polled {
                Ok(Poll::Ready(Some(output))) => outputs.push((index, output)),
                Ok(Poll::Ready(None)) => {}
                Ok(Poll::Pending) => spare.push((index, handle)),
                Err(payload) => {
                    panic.get_or_insert(payload);
                }
            }
        }

        {
            let mut queued = state.handles();
            spare.append(&mut queued);
            *queued = std::mem::take(&mut spare);
        }

        if panic.is_some() {
            state.handles().clear();
        }

        if state.spawned.load(Ordering::Acquire) == 0 && state.handles().is_empty() {
            break;
        }

        if let Some(runnable) = pool::find_task(None, &shared, usize::MAX) {
            let _ = catch_unwind(AssertUnwindSafe(|| runnable.run()));
        } else {
            shared.wait_for_progress(seen);
        }

        spare = handles;
    }
}

struct ProgressWaker(Arc<Shared>);

impl Wake for ProgressWaker {
    fn wake(self: Arc<Self>) {
        self.0.advance();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.0.advance();
    }
}

#[cfg(test)]
mod tests {
    use std::{
        future::Future,
        pin::Pin,
        sync::atomic::{AtomicUsize, Ordering},
        task::{Context, Poll},
    };

    use super::{ScopeGuard, ScopeState, Scoped};
    use crate::pool::Shared;

    struct DropProbe<'a> {
        state: &'a ScopeState<()>,
        seen: &'a AtomicUsize,
    }

    impl Future for DropProbe<'_> {
        type Output = ();

        fn poll(self: Pin<&mut Self>, _context: &mut Context<'_>) -> Poll<()> {
            Poll::Pending
        }
    }

    impl Drop for DropProbe<'_> {
        fn drop(&mut self) {
            self.seen.store(
                self.state.spawned.load(Ordering::Acquire),
                Ordering::Release,
            );
        }
    }

    #[test]
    fn a_scoped_future_drops_while_its_guard_keeps_the_scope_open() {
        let shared = Shared::new(Vec::new());
        let state = ScopeState::new();
        state.spawned.store(1, Ordering::Release);
        let seen = AtomicUsize::new(usize::MAX);

        let scoped = Scoped {
            future: DropProbe {
                state: &state,
                seen: &seen,
            },
            _guard: ScopeGuard {
                shared: &shared,
                state: &state,
            },
        };
        drop(scoped);

        assert_eq!(
            seen.load(Ordering::Acquire),
            1,
            "the future dropped after the Scope guard released the Scope",
        );
        assert_eq!(state.spawned.load(Ordering::Acquire), 0);
    }
}
