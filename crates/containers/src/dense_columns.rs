// SPDX-License-Identifier: GPL-3.0-or-later

//! The columns both dense containers share: the values in one contiguous payload, the handle of
//! each position beside it, and a position column that turns a key into its current position
//! with a single load.
//!
//! A key names a position through the position column rather than by being one, so a swap-remove
//! can repair the two keys it touched and every outstanding handle still resolves to its own
//! value. The position column has one entry per addressable key: it grows to the highest key
//! index the container has placed, never shrinks, and never overwrites a position already
//! recorded.

use super::Handle;

/// The position a key carries while it names no value. No real position reaches it: the payload
/// is bounded by the bit pool's slot space, far under `usize::MAX`.
pub(crate) const NO_POSITION: usize = usize::MAX;

/// The dense payload, its handle column and its key-to-position column.
pub(crate) struct DenseColumns<H, T> {
    /// The values, dense: `len` is the count and the whole column is a slice.
    payload: Vec<T>,
    /// The handle of the value at each position, which is what a swap-remove repairs from.
    handles: Vec<H>,
    /// Each key's current position, or [`NO_POSITION`] where the key names no value.
    positions: Vec<usize>,
}

impl<H, T> DenseColumns<H, T> {
    /// An empty set of columns, holding no value and addressing no key.
    pub(crate) fn new() -> Self {
        Self {
            payload: Vec::new(),
            handles: Vec::new(),
            positions: Vec::new(),
        }
    }

    /// How many values the payload holds.
    pub(crate) fn len(&self) -> usize {
        self.payload.len()
    }

    /// Whether the payload holds no value at all.
    pub(crate) fn is_empty(&self) -> bool {
        self.payload.is_empty()
    }

    /// The values as one contiguous slice.
    pub(crate) fn as_slice(&self) -> &[T] {
        &self.payload
    }

    /// The values as one contiguous slice, mutably.
    pub(crate) fn as_mut_slice(&mut self) -> &mut [T] {
        &mut self.payload
    }

    /// The handle of the value at `position`, or `None` past the end.
    pub(crate) fn handle_at(&self, position: usize) -> Option<H>
    where
        H: Copy,
    {
        self.handles.get(position).copied()
    }

    /// The payload and its handle column, disjoint, for a parallel zip.
    pub(crate) fn columns(&self) -> (&[H], &[T]) {
        (&self.handles, &self.payload)
    }

    /// The payload and its handle column, disjoint, mutably, for a parallel zip.
    pub(crate) fn columns_mut(&mut self) -> (&[H], &mut [T]) {
        (&self.handles, &mut self.payload)
    }

    /// Gives the position column one entry per key, never shrinking it and never overwriting a
    /// position already recorded.
    pub(crate) fn ensure_key_capacity(&mut self, keys: usize) {
        if self.positions.len() < keys {
            self.positions.resize(keys, NO_POSITION);
        }
    }

    /// Puts `value` at the end of the payload under `handle` and returns its position.
    ///
    /// The caller must have given the position column room for `handle.index()` first.
    pub(crate) fn push(&mut self, handle: H, value: T) -> usize
    where
        H: Handle,
    {
        let position = self.payload.len();

        self.payload.push(value);
        self.handles.push(handle);
        self.positions[handle.index()] = position;

        position
    }

    /// Puts `handle` and `value` at `position` and returns the value that was there.
    pub(crate) fn replace_at(&mut self, position: usize, handle: H, value: T) -> T {
        self.handles[position] = handle;

        core::mem::replace(&mut self.payload[position], value)
    }

    /// Takes the handle and value at `position` out, moving the last entry into the gap and
    /// repairing the position of the key it belonged to.
    pub(crate) fn remove_at(&mut self, position: usize) -> (H, T)
    where
        H: Handle,
    {
        let removed = self.handles.swap_remove(position);
        let value = self.payload.swap_remove(position);

        self.positions[removed.index()] = NO_POSITION;

        // The entry that was last now sits in the hole. Only the position column knows that, and
        // only rewriting it keeps that entry's handle resolving to its new home.
        if let Some(&moved) = self.handles.get(position) {
            self.positions[moved.index()] = position;
        }

        (removed, value)
    }

    /// Empties the payload and the handle column and forgets every key, keeping capacity.
    pub(crate) fn clear(&mut self) {
        self.payload.clear();
        self.handles.clear();
        self.positions.fill(NO_POSITION);
    }
}

impl<H: Handle, T> DenseColumns<H, T> {
    /// The position `handle`'s key names, or `None` where the key names no value or the
    /// position column does not address it.
    pub(crate) fn position_of(&self, handle: H) -> Option<usize> {
        let position = *self.positions.get(handle.index())?;

        if position == NO_POSITION {
            return None;
        }

        Some(position)
    }
}
