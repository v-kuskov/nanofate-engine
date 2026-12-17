// SPDX-License-Identifier: GPL-3.0-or-later

//! The [rayon::scope] that the cook uses for the Bundles of a build phase and
//! for the Members of one wave.

use rayon::scope;

/// Returns what `work` answers for every item of `items`, in the order of
/// `items`.
///
/// Each item runs in one task of a [rayon::scope], and its task writes the result
/// into the slot of the item's position in `items`, so a task that finishes early
/// waits for no other task and the results stay in the order of `items`. The scope
/// returns only after every task of it has settled.
///
/// # Panics
///
/// Panics when a task of the scope panicked, because [rayon::scope] resumes the
/// panic of a task after every task of the scope has settled.
pub(super) fn in_scope<I, R, F>(items: Vec<I>, work: F) -> Vec<R>
where
    I: Send,
    R: Send,
    F: Fn(I) -> R + Sync,
{
    let mut slots: Vec<Option<R>> = items.iter().map(|_| None).collect();
    scope(|scope| {
        for (item, slot) in items.into_iter().zip(slots.iter_mut()) {
            let work = &work;
            scope.spawn(move |_| {
                *slot = Some(work(item));
            });
        }
    });
    slots
        .into_iter()
        .map(|slot| slot.expect("every item of the scope settled"))
        .collect()
}
