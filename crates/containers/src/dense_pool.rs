// SPDX-License-Identifier: GPL-3.0-or-later

//! A pool whose live values are one contiguous array, so the whole payload is a slice.
//!
//! A handle here names a *key* -- minted by the same bit pool the sparse pool draws on --
//! rather than a position in the array. Removal swap-moves the last entry into the vacated
//! position, writes the moved entry's handle into the vacated handle slot and repairs the
//! position index, all O(1). That repair is what keeps the payload dense while every
//! outstanding handle still resolves to its own value.
//!
//! Every column is safe code: the payload is a plain `Vec<T>`, with no hole to leave
//! uninitialised, so nothing here reads memory under an occupancy claim.

use core::fmt;

use rayon::prelude::{
    IndexedParallelIterator, IntoParallelRefIterator, IntoParallelRefMutIterator, ParallelIterator,
};

use super::bit_pool::BitPool;
use super::{Handle, next_generation};

/// The position a key carries while it names no value. No real position reaches it: the
/// payload is bounded by the bit pool's slot space, far under `usize::MAX`.
const NO_POSITION: usize = usize::MAX;

/// Values in one contiguous array, with handles that survive every rearrangement.
///
/// A handle names a key, not a position, so it cannot dangle and a swap-remove cannot
/// silently repoint it: remove a value and every other handle still names its own. Freeing a
/// slot bumps its generation, so the handle just removed names nothing, and every operation
/// on it afterwards is a no-op reporting "nothing happened" -- the same bargain a weak
/// pointer makes.
///
/// The columns are separate: the values in one array, the handle of each position beside it,
/// the generations in a column that stays live where a key names nothing, and a position
/// index that turns a key into its current position with a single load. There is no hashing
/// and no probe sequence, so nothing here varies between runs.
///
/// Iteration order is unspecified; every live value is visited exactly once, paired with its
/// handle. The payload is contiguous and readable as a slice, which is what it exists for.
/// The same walk runs in parallel -- `par_iter` and `par_iter_mut` zip the handle column
/// against the payload column -- so the parallel path costs nothing to start and shares the
/// sequential walk's order and pairing.
///
/// # Panics
/// `insert` panics when the key space is exhausted. By default that is the `2^INDEX_BITS` keys
/// the handle's own index field can name, so a pool never mints an index its handle would truncate
/// away; a caller whose payload is sized off a smaller count states it with `with_limit`.
pub struct DensePool<H: Handle, T> {
    /// Occupancy, and with it the keys this pool may mint.
    slots: BitPool,
    /// The values, dense: `len` is the count and the whole column is a slice.
    payload: Vec<T>,
    /// The handle of the value at each position, which is what a swap-remove repairs from.
    handles: Vec<H>,
    /// One generation per key, live even where the key names no value.
    generations: Vec<u32>,
    /// Each key's current position, or `NO_POSITION` where the key names no value.
    positions: Vec<usize>,
}

impl<H: Handle, T> DensePool<H, T> {
    /// An empty pool, addressing no key until the first insert.
    pub fn new() -> Self {
        Self::with_limit(1usize << H::INDEX_BITS)
    }

    /// An empty pool minting at most `limit` keys, which is the ceiling a payload the pool feeds
    /// has to agree with.
    ///
    /// # Panics
    /// When `limit` is wider than the handle's index field.
    pub fn with_limit(limit: usize) -> Self {
        Self {
            slots: BitPool::with_limit(H::INDEX_BITS, limit),
            payload: Vec::new(),
            handles: Vec::new(),
            generations: Vec::new(),
            positions: Vec::new(),
        }
    }

    /// Appends `value` to the payload and returns the handle that names it.
    ///
    /// # Panics
    /// When the key space is exhausted.
    pub fn insert(&mut self, value: T) -> H {
        let key = self.slots.allocate();

        self.sync_columns();

        let handle = H::from_parts(key, self.generations[key]);
        let position = self.payload.len();

        debug_assert_eq!(
            self.positions[key], NO_POSITION,
            "a key that names no value already had a position"
        );

        self.positions[key] = position;
        self.payload.push(value);
        self.handles.push(handle);

        handle
    }

    /// Takes the value a live handle names, closing the hole behind it.
    ///
    /// A handle that is already stale reports `None` and changes nothing.
    pub fn remove(&mut self, handle: H) -> Option<T> {
        let position = self.live_position(handle)?;
        let key = handle.index();

        let value = self.payload.swap_remove(position);
        let removed = self.handles.swap_remove(position);

        // The parts rather than the values, because a handle need not be `Debug`: this prints
        // both sides the way the whole handle's equality would.
        debug_assert_eq!(
            (removed.index(), removed.generation()),
            (handle.index(), handle.generation()),
            "the position index named another handle"
        );

        self.slots.free(key);
        self.generations[key] = next_generation::<H>(self.generations[key]);
        self.positions[key] = NO_POSITION;

        // The entry that was last now sits in the hole. Only the position index knows that,
        // and only rewriting it keeps that entry's handle resolving to its new home.
        if let Some(moved) = self.handles.get(position) {
            self.positions[moved.index()] = position;
        }

        Some(value)
    }

    /// Swaps `value` into the slot a live handle names and returns the value it displaced.
    ///
    /// The handle stays valid, because a replacement keeps the slot's generation. On a stale
    /// handle this reports `None` and drops `value`, having changed nothing.
    pub fn replace(&mut self, handle: H, value: T) -> Option<T> {
        let position = self.live_position(handle)?;

        Some(core::mem::replace(&mut self.payload[position], value))
    }

    /// The value a live handle names, or `None` for a stale or free one.
    pub fn get(&self, handle: H) -> Option<&T> {
        let position = self.live_position(handle)?;

        Some(&self.payload[position])
    }

    /// The value a live handle names, mutably, or `None` for a stale or free one.
    pub fn get_mut(&mut self, handle: H) -> Option<&mut T> {
        let position = self.live_position(handle)?;

        Some(&mut self.payload[position])
    }

    /// The live values as one contiguous slice, in an unspecified order.
    pub fn as_slice(&self) -> &[T] {
        &self.payload
    }

    /// The live values as one contiguous slice, mutably, in an unspecified order.
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        &mut self.payload
    }

    /// The handle of the value at `position` in the payload, which is the index
    /// [`as_slice`](Self::as_slice) takes, or `None` past the end.
    ///
    /// A position names no value across a removal -- swap-remove moves another value there --
    /// so a caller reads this beside the slice it just indexed, not to hold on to.
    pub fn handle_at(&self, position: usize) -> Option<H> {
        self.handles.get(position).copied()
    }

    /// Each live value with its handle, walked in parallel, in an unspecified order.
    ///
    /// The columns are zipped directly, so this costs nothing to build and the handle travels
    /// beside its own value exactly as it does sequentially. The order is the sequential
    /// walk's, which is to say unspecified: today it is payload order, and no caller may rely
    /// on that.
    pub fn par_iter(&self) -> impl IndexedParallelIterator<Item = (H, &T)>
    where
        H: Send + Sync,
        T: Sync,
    {
        self.handles
            .par_iter()
            .copied()
            .zip(self.payload.par_iter())
    }

    /// Each live value with its handle, mutably and in parallel, in an unspecified order.
    ///
    /// The zip over two disjoint columns is what makes the mutable pass sound without
    /// `unsafe`: the borrow checker never sees the same column twice.
    pub fn par_iter_mut(&mut self) -> impl IndexedParallelIterator<Item = (H, &mut T)>
    where
        H: Send + Sync,
        T: Send,
    {
        let Self {
            handles, payload, ..
        } = self;

        let handles: &[H] = handles;

        handles.par_iter().copied().zip(payload.par_iter_mut())
    }

    /// How many values the pool holds.
    pub fn len(&self) -> usize {
        self.payload.len()
    }

    /// Whether the pool holds no value at all.
    pub fn is_empty(&self) -> bool {
        self.payload.is_empty()
    }

    /// Drops every value and frees every key, keeping the capacity already grown.
    pub fn clear(&mut self) {
        for key in self.slots.indices() {
            // Bumping here is what keeps a handle taken before the clear from resolving into
            // whatever these keys are given next.
            self.generations[key] = next_generation::<H>(self.generations[key]);
            self.positions[key] = NO_POSITION;
        }

        self.payload.clear();
        self.handles.clear();
        self.slots.clear();
    }

    /// Each live value with its handle, taking both out of the pool, in an unspecified order.
    ///
    /// One [`remove`](Self::remove) per yielded pair, so every handle not yet yielded keeps
    /// resolving to its own value. The pool empties as the drain goes and is left empty with
    /// its capacity kept and every handle it minted staled. Dropping the drain before it
    /// finishes drops the values it has not yielded yet and empties the pool all the same.
    pub fn drain(&mut self) -> Drain<'_, H, T> {
        Drain { pool: self }
    }

    /// Each live value with its handle, in an unspecified order.
    pub fn iter(&self) -> Iter<'_, H, T> {
        self.handles.iter().copied().zip(self.payload.iter())
    }

    /// Each live value with its handle, mutably, in an unspecified order.
    pub fn iter_mut(&mut self) -> IterMut<'_, H, T> {
        self.handles.iter().copied().zip(self.payload.iter_mut())
    }

    /// The position a handle names, if it names a live value: the liveness check is the one
    /// both pools share, and this adds the key-to-position step the dense layout needs.
    fn live_position(&self, handle: H) -> Option<usize> {
        let key = super::live_index(&self.slots, &self.generations, handle)?;
        let position = self.positions[key];

        debug_assert!(
            position < self.payload.len(),
            "a key that names a value has no position"
        );
        debug_assert!(
            self.handles[position] == handle,
            "a position named another handle"
        );

        Some(position)
    }

    /// Gives the keyed columns one entry per addressable key, which the bit pool has just
    /// grown or which they already have.
    fn sync_columns(&mut self) {
        let capacity = self.slots.capacity();

        debug_assert!(
            self.generations.len() <= capacity,
            "a column addresses keys the pool does not"
        );

        self.generations.resize(capacity, 0);
        self.positions.resize(capacity, NO_POSITION);
    }
}

impl<H: Handle, T> Default for DensePool<H, T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<H: Handle, T> fmt::Debug for DensePool<H, T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        super::debug_len(formatter, "DensePool", self.len())
    }
}

/// The live values of a [`DensePool`] with their handles.
pub type Iter<'a, H, T> =
    core::iter::Zip<core::iter::Copied<core::slice::Iter<'a, H>>, core::slice::Iter<'a, T>>;

/// The live values of a [`DensePool`] with their handles, mutably.
pub type IterMut<'a, H, T> =
    core::iter::Zip<core::iter::Copied<core::slice::Iter<'a, H>>, core::slice::IterMut<'a, T>>;

impl<'a, H: Handle, T> IntoIterator for &'a DensePool<H, T> {
    type Item = (H, &'a T);
    type IntoIter = Iter<'a, H, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a, H: Handle, T> IntoIterator for &'a mut DensePool<H, T> {
    type Item = (H, &'a mut T);
    type IntoIter = IterMut<'a, H, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

/// The live values of a [`DensePool`] with their handles, taken out of the pool.
///
/// Every value leaves the pool as its pair is yielded, so handles not yet yielded keep
/// resolving to their own values. Dropping the drain before it is finished drops the values it
/// has not yielded yet and empties the pool all the same.
#[derive(Debug)]
pub struct Drain<'a, H: Handle, T> {
    pool: &'a mut DensePool<H, T>,
}

impl<H: Handle, T> Iterator for Drain<'_, H, T> {
    type Item = (H, T);

    fn next(&mut self) -> Option<Self::Item> {
        // The last entry is the one a removal closes the gap behind, so a drain is one removal
        // per yield with no position left to repair.
        let handle = *self.pool.handles.last()?;
        let value = self
            .pool
            .remove(handle)
            .expect("a held handle did not resolve");

        Some((handle, value))
    }
}

impl<H: Handle, T> Drop for Drain<'_, H, T> {
    fn drop(&mut self) {
        for _ in self {}
    }
}

#[cfg(test)]
mod test {
    //! A dense pool: the values in one contiguous array with no hole anywhere, so the payload is
    //! a slice, while a handle keeps resolving to its own value across every swap-remove the
    //! container performs underneath -- and a stale handle is a no-op everywhere, as in the
    //! sparse pool.
    //!
    //! Every test here reads the pool through its own methods: the slice, the handles, and a
    //! reference mapping that a deterministic script of inserts and removals is checked against.

    use std::cell::Cell;
    use std::collections::BTreeMap;

    use super::DensePool;
    use crate::Handle;
    use crate::test_support::{DropCounter, Lcg, MeshHandle};

    /// The keys a pool addresses at most: `2^20`, the whole index field of the 20-bit handle
    /// these tests key on.
    const MAX_SLOTS: u32 = 1 << 20;

    /// A pool's values in a form iteration order cannot affect, for the claims that are about
    /// the contents rather than the order.
    fn ascending(pool: &DensePool<MeshHandle, u32>) -> Vec<u32> {
        let mut values = pool.as_slice().to_vec();

        values.sort_unstable();

        values
    }

    /// Every live value with its handle, ordered, so an unspecified iteration order still
    /// compares equal to the expectation.
    fn visited(pool: &DensePool<MeshHandle, u32>) -> Vec<(MeshHandle, u32)> {
        let mut entries: Vec<(MeshHandle, u32)> = pool
            .iter()
            .map(|(handle, value)| (handle, *value))
            .collect();

        entries.sort_unstable();

        entries
    }

    /// A pool built with a ceiling stops there and not at the handle's index field, and what it
    /// inserted last still resolves: the payload never grows past the slots the ceiling states,
    /// which is what a caller whose payload is sized off the count depends on.
    #[test]
    #[should_panic(expected = "a bit pool holds at most 1000 slots")]
    fn a_stated_ceiling_stops_the_pool_before_the_index_field() {
        let mut pool = DensePool::<MeshHandle, u32>::with_limit(1_000);

        for value in 0..1_000 {
            pool.insert(value);
        }

        assert_eq!(pool.as_slice().len(), 1_000);

        pool.insert(1_000);
    }

    /// The largest ceiling a caller may state is the index field itself, so a pool built with it
    /// is the pool `new` builds.
    #[test]
    #[should_panic(expected = "asks for more than the 1048576 its index field addresses")]
    fn a_ceiling_wider_than_the_index_field_is_refused() {
        DensePool::<MeshHandle, u32>::with_limit(MAX_SLOTS as usize + 1);
    }

    #[test]
    fn an_inserted_value_resolves_through_the_handle_it_returned() {
        let mut pool = DensePool::<MeshHandle, u32>::new();

        assert!(pool.is_empty(), "a new pool is not empty");

        let first = pool.insert(10);
        let second = pool.insert(20);

        assert_eq!(pool.get(first).copied(), Some(10));
        assert_eq!(pool.get(second).copied(), Some(20));
        assert_eq!(pool.len(), 2);
        assert!(!pool.is_empty());
    }

    #[test]
    fn the_payload_is_one_slice_of_exactly_the_live_values() {
        let mut pool = DensePool::<MeshHandle, u32>::new();
        let mut handles = Vec::new();

        for value in 0..5 {
            handles.push(pool.insert(value));
        }

        assert_eq!(
            pool.as_slice().len(),
            pool.len(),
            "the slice does not cover exactly the values"
        );
        assert_eq!(ascending(&pool), vec![0, 1, 2, 3, 4]);

        // A removal closes its hole, so the slice shrinks with the count and the remaining values
        // are still all there.
        assert_eq!(pool.remove(handles[1]), Some(1));
        assert_eq!(
            pool.as_slice().len(),
            4,
            "a removal left a hole in the slice"
        );
        assert_eq!(ascending(&pool), vec![0, 2, 3, 4]);
        assert_eq!(pool.as_mut_slice().len(), 4);
    }

    #[test]
    fn a_mutation_through_the_slice_is_visible_to_a_later_lookup() {
        let mut pool = DensePool::<MeshHandle, u32>::new();
        let first = pool.insert(10);
        let second = pool.insert(20);

        for value in pool.as_mut_slice() {
            *value *= 3;
        }

        assert_eq!(
            pool.get(first).copied(),
            Some(30),
            "a write through the slice was not seen by the handle"
        );
        assert_eq!(pool.get(second).copied(), Some(60));

        // And the other way round: a write through a handle is in the slice.
        *pool.get_mut(first).expect("a live handle did not resolve") = 7;
        assert!(pool.as_slice().contains(&7));
    }

    #[test]
    fn a_removal_returns_the_old_value_and_a_second_removal_reports_nothing() {
        let mut pool = DensePool::<MeshHandle, u32>::new();
        let first = pool.insert(10);
        let second = pool.insert(20);
        let third = pool.insert(30);

        assert_eq!(pool.remove(first), Some(10));
        assert_eq!(pool.remove(first), None, "a second removal answered");
        assert_eq!(pool.len(), 2, "a second removal changed the count");
        assert_eq!(pool.get(first), None, "a removed handle still resolves");
        assert_eq!(
            pool.get(second).copied(),
            Some(20),
            "a removal disturbed a neighbor"
        );
        assert_eq!(
            pool.get(third).copied(),
            Some(30),
            "a removal disturbed the value a swap-remove moved"
        );
        assert_eq!(ascending(&pool), vec![20, 30]);
    }

    #[test]
    fn every_operation_on_a_stale_handle_is_a_no_op() {
        let mut pool = DensePool::<MeshHandle, u32>::new();
        let removed = pool.insert(0);
        let live = pool.insert(1);
        pool.insert(2);

        assert_eq!(pool.remove(removed), Some(0));

        // Every way a handle can name nothing, in one list.
        let stale = [
            removed,
            MeshHandle::from_parts(9, 0),
            MeshHandle::INVALID,
            MeshHandle::from_parts(live.index(), live.generation() + 1),
        ];
        let expected = visited(&pool);
        let expected_values = ascending(&pool);

        // And every operation that takes one, against each of them. One matrix rather than a case
        // per operation: "nothing happened" is the same claim everywhere.
        for handle in stale {
            assert_eq!(pool.get(handle), None, "get on {handle:?} answered");
            assert_eq!(pool.get_mut(handle), None, "get_mut on {handle:?} answered");
            assert_eq!(pool.remove(handle), None, "remove on {handle:?} answered");
            assert_eq!(
                pool.replace(handle, 7),
                None,
                "replace on {handle:?} answered"
            );
            assert_eq!(
                pool.len(),
                expected.len(),
                "an operation on {handle:?} changed the count"
            );
            assert_eq!(
                visited(&pool),
                expected,
                "an operation on {handle:?} changed the contents"
            );
            assert_eq!(
                ascending(&pool),
                expected_values,
                "an operation on {handle:?} changed the payload"
            );
        }
    }

    #[test]
    fn a_freed_key_mints_a_handle_distinct_from_the_one_just_removed() {
        let mut pool = DensePool::<MeshHandle, u32>::new();
        let first = pool.insert(10);

        assert_eq!(pool.remove(first), Some(10));

        let second = pool.insert(20);

        assert_eq!(second.index(), first.index(), "the key was not reused");
        assert_ne!(
            second.generation(),
            first.generation(),
            "reuse minted the same generation"
        );
        assert_ne!(second, first, "reuse minted the same handle");
        assert_eq!(
            pool.get(first),
            None,
            "the old handle resolved into the new value"
        );
        assert_eq!(pool.get(second).copied(), Some(20));
    }

    #[test]
    fn replacing_keeps_the_handle_and_returns_the_displaced_value() {
        let mut pool = DensePool::<MeshHandle, u32>::new();
        let first = pool.insert(10);

        assert_eq!(pool.replace(first, 11), Some(10));
        assert_eq!(
            pool.get(first).copied(),
            Some(11),
            "a replacement invalidated the handle"
        );
        assert_eq!(pool.as_slice(), &[11]);
        assert_eq!(pool.len(), 1);
    }

    #[test]
    fn a_handle_keeps_resolving_across_a_scripted_run_of_inserts_and_removals() {
        let mut script = Lcg::new(0xD3E5E);
        let mut pool = DensePool::<MeshHandle, u32>::new();
        let mut reference: BTreeMap<MeshHandle, u32> = BTreeMap::new();
        let mut live: Vec<MeshHandle> = Vec::new();
        let mut next_value = 0;

        // Two removals per insert on average, so keys are reused throughout and swap-removes
        // rearrange the payload underneath the handles the reference still holds.
        for _ in 0..2_000 {
            if live.is_empty() || script.below(3) != 0 {
                let value = next_value;
                next_value += 1;

                let handle = pool.insert(value);

                assert!(
                    reference.insert(handle, value).is_none(),
                    "an insert minted a handle that was already live"
                );
                live.push(handle);
            } else {
                let choice = script.below(live.len());
                let handle = live.swap_remove(choice);
                let expected = reference.remove(&handle).expect("a live handle");

                assert_eq!(
                    pool.remove(handle),
                    Some(expected),
                    "a removal lost its value"
                );
                assert_eq!(pool.get(handle), None, "a removed handle still resolved");
            }

            assert_eq!(
                pool.len(),
                reference.len(),
                "the count drifted from the reference"
            );
            assert_eq!(
                pool.as_slice().len(),
                reference.len(),
                "the slice stopped covering exactly the live values"
            );

            // Every handle the reference still calls live has to name its own value, which is the
            // whole claim: a rearrangement the container made cannot repoint one of them.
            for (handle, value) in &reference {
                assert_eq!(
                    pool.get(*handle),
                    Some(value),
                    "a live handle stopped resolving"
                );
            }
        }

        assert!(
            reference.len() > 1,
            "the script left nothing to check: {} live",
            reference.len()
        );

        assert_eq!(
            visited(&pool),
            reference
                .iter()
                .map(|(handle, value)| (*handle, *value))
                .collect::<Vec<_>>(),
            "iteration did not visit each live value with its handle exactly once"
        );

        let mut expected_values: Vec<u32> = reference.values().copied().collect();

        expected_values.sort_unstable();

        assert_eq!(
            ascending(&pool),
            expected_values,
            "the slice does not hold the live values"
        );
    }

    #[test]
    fn a_handle_keeps_resolving_after_the_container_grows() {
        let mut pool = DensePool::<MeshHandle, u32>::new();
        let first = pool.insert(0);
        let mut handles = vec![first];

        // Past the first 4096-slot step, so at least one growth step happened underneath.
        for value in 1..5_000 {
            handles.push(pool.insert(value));
        }

        assert_eq!(pool.len(), 5_000);
        assert_eq!(pool.as_slice().len(), 5_000);

        for (value, handle) in handles.iter().enumerate() {
            assert_eq!(
                pool.get(*handle).copied(),
                Some(value as u32),
                "a handle taken before a growth step stopped resolving"
            );
        }
    }

    #[test]
    fn iteration_yields_each_live_value_with_its_handle_exactly_once() {
        let mut pool = DensePool::<MeshHandle, u32>::new();
        let first = pool.insert(10);
        let second = pool.insert(20);
        let third = pool.insert(30);

        assert_eq!(pool.remove(first), Some(10));

        let mut seen: Vec<(MeshHandle, u32)> = pool
            .iter()
            .map(|(handle, value)| (handle, *value))
            .collect();

        seen.sort_unstable();

        assert_eq!(
            seen,
            vec![(second, 20), (third, 30)],
            "iteration skipped, duplicated or mispaired a value"
        );

        for (handle, value) in &pool {
            assert_eq!(
                pool.get(handle).copied(),
                Some(*value),
                "a yielded handle did not resolve to the value yielded with it"
            );
        }

        let mut visited_handles = Vec::new();

        for (handle, value) in &mut pool {
            *value += 1;
            visited_handles.push(handle);
        }

        visited_handles.sort_unstable();
        assert_eq!(visited_handles, vec![second, third]);

        let count = pool.iter_mut().map(|(_, value)| *value *= 2).count();

        assert_eq!(count, 2);

        let mut doubled = pool.as_slice().to_vec();

        doubled.sort_unstable();
        assert_eq!(
            doubled,
            vec![42, 62],
            "a mutation through iteration was lost"
        );
        assert_eq!(DensePool::<MeshHandle, u32>::new().iter().count(), 0);
    }

    #[test]
    fn count_and_clear_behave_like_a_container() {
        let mut pool = DensePool::<MeshHandle, u32>::new();

        assert!(pool.is_empty(), "a new pool is not empty");
        assert_eq!(pool.len(), 0);
        assert_eq!(pool.as_slice(), &[] as &[u32]);

        let first = pool.insert(10);
        let second = pool.insert(20);
        pool.insert(30);

        assert_eq!(pool.len(), 3);
        assert_eq!(pool.remove(second), Some(20));
        assert_eq!(pool.len(), 2, "a removed value was still counted");

        pool.clear();

        assert!(pool.is_empty(), "a cleared pool still holds values");
        assert_eq!(pool.len(), 0);
        assert_eq!(pool.as_slice(), &[] as &[u32]);
        assert_eq!(pool.iter().count(), 0, "a cleared pool still iterates");
        assert_eq!(
            pool.get(first),
            None,
            "a cleared pool still resolves a handle"
        );

        let third = pool.insert(40);

        assert_ne!(
            third, first,
            "a cleared key minted the generation it had before"
        );
        assert_eq!(pool.len(), 1);
        assert_eq!(pool.get(third).copied(), Some(40));
    }

    #[test]
    fn an_removed_value_drops_once_and_the_container_drops_only_live_values() {
        let drops = Cell::new(0);

        {
            let mut pool = DensePool::<MeshHandle, DropCounter<'_>>::new();
            let first = pool.insert(DropCounter::new(&drops, 0));
            pool.insert(DropCounter::new(&drops, 1));
            let third = pool.insert(DropCounter::new(&drops, 2));

            // The first insertion, so the swap-remove moves the last value into its position:
            // the path a drop bug would take.
            let removed = pool.remove(first).expect("a live handle did not resolve");

            assert_eq!(removed.tag(), 0);
            assert_eq!(
                drops.get(),
                0,
                "a removed value dropped before it left the pool"
            );

            drop(removed);

            assert_eq!(drops.get(), 1, "a removed value did not drop exactly once");

            assert!(pool.remove(first).is_none(), "removing the hole answered");
            assert_eq!(
                drops.get(),
                1,
                "the hole the removal left dropped something"
            );

            // The value moved into the hole is still live and still whole.
            assert_eq!(
                pool.get(third)
                    .expect("the moved value stopped resolving")
                    .tag(),
                2
            );

            let displaced = pool
                .replace(third, DropCounter::new(&drops, 10))
                .expect("a live handle did not resolve");

            assert_eq!(displaced.tag(), 2);
            assert_eq!(
                drops.get(),
                1,
                "a replacement dropped the value it displaced early"
            );

            drop(displaced);

            assert_eq!(
                drops.get(),
                2,
                "a replacement did not drop what it displaced once"
            );

            // A stale handle is handed no value: the value passed to it is dropped instead.
            assert!(pool.replace(first, DropCounter::new(&drops, 11)).is_none());
            assert_eq!(drops.get(), 3, "a stale replacement did not drop its value");

            assert_eq!(pool.len(), 2);

            let mut tags: Vec<u32> = pool.as_slice().iter().map(DropCounter::tag).collect();

            tags.sort_unstable();
            assert_eq!(tags, vec![1, 10], "the live values are not the ones left");
        }

        // Only the two live values were left to drop.
        assert_eq!(
            drops.get(),
            5,
            "the pool dropped more or fewer than its live values"
        );
    }

    #[test]
    #[should_panic(expected = "at most 1048576 slots")]
    fn an_insert_past_the_key_space_panics() {
        let mut pool = DensePool::<MeshHandle, u32>::new();

        for value in 0..MAX_SLOTS {
            pool.insert(value);
        }

        assert_eq!(pool.len(), MAX_SLOTS as usize);

        // The one past the ceiling: the handle's 20-bit index field is spent, and a pool that
        // grew further would mint an index `from_parts` truncates away.
        pool.insert(0);
    }

    #[test]
    fn draining_yields_every_live_value_with_its_handle_exactly_once() {
        let mut pool = DensePool::<MeshHandle, u32>::new();
        let mut handles = Vec::new();

        for value in 0..6 {
            handles.push(pool.insert(value));
        }

        assert_eq!(pool.remove(handles[2]), Some(2), "a removal lost its value");

        let mut drained: Vec<(MeshHandle, u32)> = pool.drain().collect();

        drained.sort_by_key(|(handle, _)| handle.index());

        assert_eq!(
            drained,
            vec![
                (handles[0], 0),
                (handles[1], 1),
                (handles[3], 3),
                (handles[4], 4),
                (handles[5], 5)
            ],
            "a drain skipped, duplicated or mispaired a value"
        );
        assert!(pool.is_empty(), "a drained pool still holds values");
        assert!(
            pool.as_slice().is_empty(),
            "a drained pool still holds a payload"
        );

        for handle in handles {
            assert_eq!(
                pool.get(handle),
                None,
                "a drained pool still resolves a handle"
            );
        }
    }

    #[test]
    fn a_drain_frees_every_key_and_stales_every_handle_it_took() {
        let mut pool = DensePool::<MeshHandle, u32>::new();
        let first = pool.insert(10);
        let second = pool.insert(20);

        let mut drained: Vec<(MeshHandle, u32)> = pool.drain().collect();

        drained.sort_by_key(|(handle, _)| handle.index());

        assert_eq!(drained, vec![(first, 10), (second, 20)]);

        let reused = pool.insert(30);

        assert_eq!(
            reused.index(),
            first.index(),
            "a drained key was not reused"
        );
        assert_ne!(
            reused, first,
            "a drained key minted the generation it had before"
        );
        assert_eq!(
            pool.get(first),
            None,
            "an old handle resolved into the new value"
        );
        assert_eq!(
            pool.get(second),
            None,
            "an old handle resolved after a drain"
        );
        assert_eq!(pool.get(reused).copied(), Some(30));
    }

    #[test]
    fn a_drain_dropped_early_still_empties_the_pool_and_drops_the_rest() {
        let drops = Cell::new(0);

        {
            let mut pool = DensePool::<MeshHandle, DropCounter<'_>>::new();
            pool.insert(DropCounter::new(&drops, 0));
            pool.insert(DropCounter::new(&drops, 1));
            pool.insert(DropCounter::new(&drops, 2));

            let mut drain = pool.drain();
            let (_, yielded) = drain.next().expect("a drain yielded nothing");

            assert_eq!(
                drops.get(),
                0,
                "a yielded value dropped before it left the drain"
            );

            drop(drain);

            assert!(pool.is_empty(), "a dropped drain left values behind");
            assert_eq!(pool.len(), 0);
            assert_eq!(
                drops.get(),
                2,
                "a dropped drain did not drop the rest exactly once"
            );

            drop(yielded);
        }

        assert_eq!(drops.get(), 3, "a value dropped more or fewer than once");
    }

    #[test]
    fn debug_is_bounded_and_default_is_empty() {
        let mut pool = DensePool::<MeshHandle, String>::default();

        assert!(pool.is_empty());

        pool.insert("a value too large to print".to_owned());

        let printed = format!("{pool:?}");

        assert!(
            printed.contains("DensePool"),
            "the type is not named: {printed}"
        );
        assert!(
            printed.contains("len: 1"),
            "the count is not shown: {printed}"
        );
        assert!(
            !printed.contains("too large"),
            "Debug printed the contents: {printed}"
        );
    }
}

#[cfg(test)]
mod test_rayon {
    //! Rayon over the dense pool: ordinary parallel adapters -- map, filter, reduce, collect --
    //! run over the payload with each item's handle beside it, a mutable pass writes every item in
    //! place and a later sequential read sees the writes, and every live item is visited exactly
    //! once. No feature flag turns any of it on: the parallel path is part of the pool.

    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::DensePool;
    use crate::Handle;
    use crate::test_support::MeshHandle;
    use rayon::prelude::*;

    /// A pool holding `0..count`, plus the handles it minted, so an expectation can be written
    /// down and every write checked against the item it was supposed to land on.
    fn filled(count: u32) -> (DensePool<MeshHandle, u32>, Vec<MeshHandle>) {
        let mut pool = DensePool::new();
        let handles = (0..count).map(|value| pool.insert(value)).collect();

        (pool, handles)
    }

    #[test]
    fn a_parallel_map_carries_each_value_beside_its_own_handle() {
        let (pool, _) = filled(1_000);

        let mut mapped: Vec<(MeshHandle, u32)> = pool
            .par_iter()
            .map(|(handle, value)| (handle, value * 2))
            .collect();
        mapped.sort_unstable();

        let mut expected: Vec<(MeshHandle, u32)> = pool
            .iter()
            .map(|(handle, value)| (handle, value * 2))
            .collect();
        expected.sort_unstable();

        assert_eq!(
            mapped, expected,
            "the parallel map disagreed with the sequential one"
        );

        // The pairing, checked through the pool's own lookup rather than against another pass over
        // the same columns.
        for (handle, doubled) in mapped {
            let live = pool.get(handle).copied();

            assert_eq!(
                live.map(|value| value * 2),
                Some(doubled),
                "a handle travelled beside another item's value"
            );
        }
    }

    #[test]
    fn parallel_filter_and_reduce_agree_with_the_sequential_ones() {
        let (pool, _) = filled(1_000);

        let parallel: u32 = pool
            .par_iter()
            .filter(|(_, value)| **value % 3 == 0)
            .map(|(_, value)| *value)
            .reduce(|| 0, |left, right| left + right);
        let sequential: u32 = pool
            .iter()
            .filter(|(_, value)| **value % 3 == 0)
            .map(|(_, value)| *value)
            .sum();

        assert!(
            sequential > 0,
            "the filter selected nothing, so the claim is empty"
        );
        assert_eq!(
            parallel, sequential,
            "the parallel filter and reduce disagreed with the sequential ones"
        );
    }

    #[test]
    fn a_parallel_collect_builds_the_same_set_as_sequential_iteration() {
        let (mut pool, _) = filled(64);
        let mut handles: Vec<MeshHandle> = pool.iter().map(|(handle, _)| handle).collect();

        // Holes, because the payload is dense but the key set need not be.
        for handle in handles.iter().step_by(5) {
            pool.remove(*handle);
        }
        handles.retain(|handle| pool.get(*handle).is_some());

        let mut parallel: Vec<MeshHandle> = pool
            .par_iter()
            .filter(|(_, value)| **value % 2 == 0)
            .map(|(handle, _)| handle)
            .collect();
        let mut sequential: Vec<MeshHandle> = pool
            .iter()
            .filter(|(_, value)| **value % 2 == 0)
            .map(|(handle, _)| handle)
            .collect();

        parallel.sort_unstable();
        sequential.sort_unstable();

        assert_eq!(
            parallel, sequential,
            "the parallel collect gathered a different set"
        );
    }

    #[test]
    fn a_parallel_mutable_pass_writes_every_item_in_place() {
        let (mut pool, handles) = filled(1_000);

        // The handle decides the value, so a write that landed on another item would not match its
        // own handle afterwards.
        pool.par_iter_mut()
            .for_each(|(handle, value)| *value = handle.index() as u32 + 1);

        let expected: u32 = (1..=1_000).sum();

        assert_eq!(
            pool.as_slice().iter().sum::<u32>(),
            expected,
            "the slice does not hold exactly the written values"
        );

        for handle in &handles {
            assert_eq!(
                pool.get(*handle).copied(),
                Some(handle.index() as u32 + 1),
                "a parallel write landed on another item"
            );
        }
    }

    #[test]
    fn a_parallel_mutable_pass_over_a_pool_with_holes_touches_only_live_items() {
        let (mut pool, handles) = filled(300);

        for handle in handles.iter().step_by(3) {
            pool.remove(*handle);
        }

        pool.par_iter_mut().for_each(|(_, value)| *value += 1);

        let mut seen = pool.as_slice().to_vec();
        seen.sort_unstable();

        let mut expected: Vec<u32> = (0..300).filter(|value| value % 3 != 0).collect();
        for value in &mut expected {
            *value += 1;
        }
        expected.sort_unstable();

        assert_eq!(seen, expected, "the parallel pass wrote the wrong values");
    }

    #[test]
    fn parallel_iteration_visits_every_live_item_exactly_once() {
        let (mut pool, handles) = filled(500);

        // Holes leave the payload dense while the key set is not, so a pass that visited by key
        // rather than by item would show up here.
        for handle in handles.iter().step_by(3) {
            pool.remove(*handle);
        }

        let visits = AtomicUsize::new(0);
        let mut seen: Vec<MeshHandle> = pool
            .par_iter()
            .map(|(handle, _)| {
                visits.fetch_add(1, Ordering::Relaxed);

                handle
            })
            .collect();
        seen.sort_unstable();

        let mut live: Vec<MeshHandle> = pool.iter().map(|(handle, _)| handle).collect();
        live.sort_unstable();

        assert_eq!(
            visits.load(Ordering::Relaxed),
            pool.len(),
            "the parallel pass visited a different number of items than the pool holds"
        );
        assert_eq!(
            seen, live,
            "the parallel pass visited a different set of handles than sequential iteration"
        );
    }

    #[test]
    fn parallel_iteration_over_an_empty_pool_visits_nothing() {
        let mut pool = DensePool::<MeshHandle, u32>::new();

        assert_eq!(pool.par_iter().count(), 0, "an empty pool yielded items");

        pool.par_iter_mut()
            .for_each(|_| panic!("an empty pool yielded a mutable item"));
    }
}
