// SPDX-License-Identifier: GPL-3.0-or-later

//! A pool of reusable slots: handles, with holes where values were removed.

use core::fmt;
use core::marker::PhantomData;
use core::mem::MaybeUninit;

use super::Handle;
use super::bit_pool::BitPool;
use super::bits::Indices;
use super::next_generation;

/// Reusable slots with holes, iterated in ascending index order.
///
/// A handle names a slot rather than a pointer, so it cannot dangle; freeing a slot bumps its
/// generation, so the handle just removed names nothing. Every operation on that handle
/// afterwards is a no-op reporting "nothing happened" -- the same bargain a weak pointer makes.
///
/// The columns are separate: the values in a `MaybeUninit` column, the generations in a
/// column that stays live even where a slot is a hole, and occupancy in a two-level bitmask
/// whose allocation prefers the lowest free index, so a burst of inserts lands contiguously.
///
/// `insert` reports an exhausted slot space as `Err(value)`, handing the value back unchanged.
/// By default the slot space is the `2^INDEX_BITS` slots the handle's own index field can name,
/// so a pool never mints an index its handle would truncate away.
pub struct SparsePool<H: Handle, T> {
    /// Occupancy, and with it the lowest free index.
    slots: BitPool,
    /// One generation per slot, live even where the slot is a hole.
    generations: Vec<u32>,
    /// The values, initialised only where `slots` says the slot is occupied.
    payload: Vec<MaybeUninit<T>>,
    /// `H` is minted, never stored: a handle is computed from an index and the generation
    /// column. The fn pointer keeps the pool `Send` and `Sync` whatever `H` grows.
    handle: PhantomData<fn() -> H>,
}

impl<H: Handle, T> SparsePool<H, T> {
    /// An empty pool, addressing no slots until the first insert.
    pub fn new() -> Self {
        Self::from_slots(BitPool::new(H::INDEX_BITS))
    }

    /// An empty pool holding at most `limit` slots, which is the ceiling a payload the pool
    /// feeds has to agree with, or `None` when `limit` is wider than the handle's index field.
    pub fn with_limit(limit: usize) -> Option<Self> {
        BitPool::with_limit(H::INDEX_BITS, limit).map(Self::from_slots)
    }

    /// An empty pool over the given occupancy column.
    fn from_slots(slots: BitPool) -> Self {
        Self {
            slots,
            generations: Vec::new(),
            payload: Vec::new(),
            handle: PhantomData,
        }
    }

    /// Places `value` in the lowest free slot and returns the handle that names it.
    ///
    /// Returns `Err(value)` with the value unchanged when the slot space is exhausted.
    pub fn insert(&mut self, value: T) -> Result<H, T> {
        let Some(index) = self.slots.allocate() else {
            return Err(value);
        };

        self.sync_columns();

        self.payload[index].write(value);

        Ok(H::from_parts(index, self.generations[index]))
    }

    /// Takes the value a live handle names, leaving a hole.
    ///
    /// A handle that is already stale reports `None` and changes nothing.
    pub fn remove(&mut self, handle: H) -> Option<T> {
        let index = self.live_index(handle)?;

        Some(self.take_at(index))
    }

    /// Moves the value at `index` out, frees the slot and bumps its generation.
    ///
    /// The caller has already checked that `index` is occupied.
    #[expect(
        unsafe_code,
        reason = "the caller resolved this slot through `live_index` or its occupancy bit, so the entry `insert` wrote is initialised; the value moves out before the bit is freed"
    )]
    fn take_at(&mut self, index: usize) -> T {
        // SAFETY: the occupancy bit for this slot is set because the caller checked it, and
        // only `insert` sets it, after writing the payload; nothing else clears the bit before
        // this read. So the entry is initialised, and `&mut self` makes this the only access
        // to it.
        let value = unsafe { self.payload[index].assume_init_read() };

        // Freeing only after the move: the bit is the claim that the entry was live.
        self.slots.free(index);
        self.generations[index] = next_generation::<H>(self.generations[index]);

        value
    }

    /// Swaps `value` into a live slot and returns the value it displaced.
    ///
    /// The handle stays valid, because a replacement keeps the slot's generation. On a stale
    /// handle this reports `None` and drops `value`, having changed nothing.
    #[expect(
        unsafe_code,
        reason = "`live_index` returned this slot, so the occupancy bit is set and the entry `insert` wrote is initialised; the slot is rewritten in place and keeps its generation"
    )]
    pub fn replace(&mut self, handle: H, value: T) -> Option<T> {
        let index = self.live_index(handle)?;

        // SAFETY: as `remove`: the bit is set, so the entry is initialised, and `&mut self`
        // makes this the only access to it.
        let previous = unsafe { self.payload[index].assume_init_read() };

        self.payload[index].write(value);

        Some(previous)
    }

    /// The value a live handle names, or `None` for a stale or free one.
    #[expect(
        unsafe_code,
        reason = "`live_index` checked the occupancy bit and the generation, so the entry `insert` wrote is initialised and nothing moved it out; the shared borrow keeps that true"
    )]
    pub fn get(&self, handle: H) -> Option<&T> {
        let index = self.live_index(handle)?;

        // SAFETY: the bit is set, so `insert` wrote this entry and nothing has moved it out
        // since; the shared borrow of `self` holds every one of those facts still.
        Some(unsafe { self.payload[index].assume_init_ref() })
    }

    /// The value a live handle names, mutably, or `None` for a stale or free one.
    #[expect(
        unsafe_code,
        reason = "`live_index` checked the occupancy bit and the generation, so the entry is initialised, and the exclusive borrow makes the reference the only one"
    )]
    pub fn get_mut(&mut self, handle: H) -> Option<&mut T> {
        let index = self.live_index(handle)?;

        // SAFETY: as `get`, and the exclusive borrow makes this the only reference to it.
        Some(unsafe { self.payload[index].assume_init_mut() })
    }

    /// How many values the pool holds; holes are not counted.
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    /// Whether the pool holds no value at all.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Drops every value and frees every slot, keeping the capacity already grown.
    #[expect(
        unsafe_code,
        reason = "the bit pool reports only slots whose occupancy bit is set, so every entry it drops was written by `insert` and never moved out"
    )]
    pub fn clear(&mut self) {
        for index in self.slots.indices() {
            // SAFETY: the bit is set, so `insert` wrote this entry and nothing has moved it
            // out; `&mut self` makes dropping it the only access.
            unsafe { self.payload[index].assume_init_drop() };

            // Bumping here is what keeps a handle taken before the clear from resolving into
            // whatever these slots are given next.
            self.generations[index] = next_generation::<H>(self.generations[index]);
        }

        self.slots.clear();
    }

    /// Each live value with its handle, taking both out of the pool, in ascending index order.
    ///
    /// The pool empties as the drain goes and is left empty with its capacity kept, exactly as
    /// [`clear`](Self::clear) leaves it: every slot is freed and its generation bumped, so a
    /// handle minted before the drain names nothing afterwards, whatever the slots are given
    /// next. Dropping the drain before it finishes drops the values it has not yielded yet and
    /// empties the pool all the same.
    pub fn drain(&mut self) -> Drain<'_, H, T> {
        Drain {
            pool: self,
            cursor: 0,
        }
    }

    /// Each live value with its handle, in ascending index order.
    pub fn iter(&self) -> impl Iterator<Item = (H, &T)> + '_ {
        self.into_iter()
    }

    /// Each live value with its handle, mutably, in ascending index order.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (H, &mut T)> + '_ {
        self.into_iter()
    }

    /// The slot a handle names, if it names a live one. Shared with the dense pool, which asks
    /// the same question of the same pair of columns.
    fn live_index(&self, handle: H) -> Option<usize> {
        super::live_index(&self.slots, &self.generations, handle)
    }

    /// Gives both columns one entry per addressable slot, which the bit pool has just grown
    /// or which they already have.
    fn sync_columns(&mut self) {
        let capacity = self.slots.capacity();

        self.payload.resize_with(capacity, MaybeUninit::uninit);
        self.generations.resize(capacity, 0);
    }
}

impl<H: Handle, T> Default for SparsePool<H, T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<H: Handle, T> Drop for SparsePool<H, T> {
    #[expect(
        unsafe_code,
        reason = "an occupied slot holds the value `insert` wrote and nothing moved it out, and the pool is going away, so each entry is dropped exactly once"
    )]
    fn drop(&mut self) {
        for index in self.slots.indices() {
            // SAFETY: a live slot holds the value `insert` wrote and nothing moved out, and
            // the pool is going away, so this is the last access to it. A hole is not
            // reported, so a hole is never dropped twice.
            unsafe { self.payload[index].assume_init_drop() };
        }
    }
}

impl<H: Handle, T> fmt::Debug for SparsePool<H, T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        super::debug_len(formatter, "SparsePool", self.len())
    }
}

impl<'a, H: Handle, T> IntoIterator for &'a SparsePool<H, T> {
    type Item = (H, &'a T);
    type IntoIter = Iter<'a, H, T>;

    fn into_iter(self) -> Self::IntoIter {
        Iter {
            slots: self.slots.indices(),
            generations: &self.generations,
            payload: &self.payload,
            handle: PhantomData,
        }
    }
}

impl<'a, H: Handle, T> IntoIterator for &'a mut SparsePool<H, T> {
    type Item = (H, &'a mut T);
    type IntoIter = IterMut<'a, H, T>;

    fn into_iter(self) -> Self::IntoIter {
        IterMut {
            slots: self.slots.indices(),
            generations: &self.generations,
            payload: &mut self.payload,
            handle: PhantomData,
        }
    }
}

/// The live values of a [`SparsePool`] with their handles, ascending.
#[derive(Debug)]
pub struct Iter<'a, H: Handle, T> {
    slots: Indices<'a>,
    generations: &'a [u32],
    payload: &'a [MaybeUninit<T>],
    handle: PhantomData<fn() -> H>,
}

impl<'a, H: Handle, T> Iterator for Iter<'a, H, T> {
    type Item = (H, &'a T);

    #[expect(
        unsafe_code,
        reason = "the bit pool reports only slots whose occupancy bit is set, so the entry is initialised, and a shared reference claims no exclusivity"
    )]
    fn next(&mut self) -> Option<Self::Item> {
        let index = self.slots.next()?;
        let generations: &'a [u32] = self.generations;
        let payload: &'a [MaybeUninit<T>] = self.payload;

        // SAFETY: the bit pool reports only slots whose occupancy bit is set, which makes
        // this entry initialised; several shared references to it are the point of a shared
        // iterator, so no exclusivity is claimed.
        let value = unsafe { payload[index].assume_init_ref() };

        Some((H::from_parts(index, generations[index]), value))
    }
}

/// The live values of a [`SparsePool`] with their handles, ascending and mutable.
///
/// One `&mut` per ascending index, each handed out exactly once: the pointer walk below is
/// the invariant this pair names, and the bit pool guarantees the rest.
#[derive(Debug)]
pub struct IterMut<'a, H: Handle, T> {
    slots: Indices<'a>,
    generations: &'a [u32],
    payload: &'a mut [MaybeUninit<T>],
    handle: PhantomData<fn() -> H>,
}

impl<'a, H: Handle, T> Iterator for IterMut<'a, H, T> {
    type Item = (H, &'a mut T);

    #[expect(
        unsafe_code,
        reason = "the bit pool reports each occupied index once in ascending order, so no two `&mut` alias and each entry is initialised"
    )]
    fn next(&mut self) -> Option<Self::Item> {
        let index = self.slots.next()?;
        let generations: &'a [u32] = self.generations;
        let base: *mut MaybeUninit<T> = self.payload.as_mut_ptr();

        // SAFETY: the bit pool yields each occupied slot exactly once, ascending, so this
        // index has not been handed out before and never will be again by this iterator; the
        // entry is initialised because its occupancy bit is set. One `&mut` per index, which
        // is exactly the disjointness `split_at_mut` would have to express here.
        let value = unsafe { (&mut *base.add(index)).assume_init_mut() };

        Some((H::from_parts(index, generations[index]), value))
    }
}

/// The live values of a [`SparsePool`] with their handles, taken out of the pool, ascending.
///
/// Every value leaves the pool as its pair is yielded, so handles not yet yielded keep
/// resolving to their own values. Dropping the drain before it is finished drops the values it
/// has not yielded yet and empties the pool all the same.
#[derive(Debug)]
pub struct Drain<'a, H: Handle, T> {
    pool: &'a mut SparsePool<H, T>,
    /// The next index to look at: every slot below it is a hole or has been yielded already.
    cursor: usize,
}

impl<H: Handle, T> Iterator for Drain<'_, H, T> {
    type Item = (H, T);

    fn next(&mut self) -> Option<Self::Item> {
        while self.cursor < self.pool.payload.len() {
            let index = self.cursor;

            self.cursor += 1;

            if !self.pool.slots.is_used(index) {
                continue;
            }

            // The handle is taken from the generation the slot still carries, so the pair
            // yielded names the value the removal below takes out.
            let handle = H::from_parts(index, self.pool.generations[index]);
            let value = self.pool.take_at(index);

            return Some((handle, value));
        }

        None
    }
}

impl<H: Handle, T> Drop for Drain<'_, H, T> {
    fn drop(&mut self) {
        for _ in self {}
    }
}

#[cfg(test)]
mod test {
    //! A sparse pool: reusable slots with holes, so a value keeps its index across other
    //! values' removals, a stale handle is a no-op everywhere, and iteration is ascending.
    //!
    //! Every test here goes through the pool's own methods: none reads the occupancy bitmask,
    //! so the two-level shape is pinned by what it buys -- a burst of inserts landing
    //! contiguously, capacity stepping in 4096-slot units and keeping old handles valid, and a
    //! hard ceiling of `2^20` slots where an insert reports the value back.

    use std::cell::Cell;
    use std::collections::BTreeMap;

    use super::SparsePool;
    use crate::Handle;
    use crate::test_support::{DropCounter, Lcg, MeshHandle};

    /// The slots a pool addresses at most: `2^20`, the whole index field of the 20-bit handle
    /// these tests key on.
    const MAX_SLOTS: u32 = 1 << 20;

    /// A pool built with a ceiling stops there and not at the handle's index field, and the
    /// handle it minted last still resolves: the slots the pool never reached are never handed
    /// out, which is what keeps a payload sized off the ceiling reachable. The refusal hands the
    /// value back unchanged and leaves the pool usable.
    #[test]
    fn a_stated_ceiling_stops_the_pool_before_the_index_field() {
        let mut pool =
            SparsePool::<MeshHandle, u32>::with_limit(1_000).expect("a ceiling within the field");

        let first = pool
            .insert(0)
            .expect("an insert inside the ceiling succeeded");

        for value in 1..1_000 {
            pool.insert(value)
                .expect("an insert inside the ceiling succeeded");
        }

        assert_eq!(pool.len(), 1_000);

        assert_eq!(
            pool.insert(1_000),
            Err(1_000),
            "an insert past the ceiling did not hand the value back unchanged"
        );
        assert_eq!(pool.len(), 1_000, "a refused insert changed the count");
        assert_eq!(
            pool.get(first).copied(),
            Some(0),
            "a refused insert disturbed a live value"
        );

        // The refusal is not terminal: freeing a slot lets the next insert succeed.
        assert_eq!(pool.remove(first), Some(0));
        let reused = pool
            .insert(1_001)
            .expect("an insert after a removal below the ceiling succeeded");

        assert_eq!(
            reused.index(),
            first.index(),
            "the freed slot was not reused"
        );
        assert_ne!(reused, first, "reuse minted the same handle");
        assert_eq!(
            pool.get(first),
            None,
            "the stale handle resolved into the new value"
        );
        assert_eq!(pool.get(reused).copied(), Some(1_001));
    }

    /// The largest ceiling a caller may state is the index field itself, so a pool built with it
    /// is the pool `new` builds.
    #[test]
    fn a_ceiling_wider_than_the_index_field_is_refused() {
        assert!(
            SparsePool::<MeshHandle, u32>::with_limit(MAX_SLOTS as usize + 1).is_none(),
            "a ceiling past the index field was accepted"
        );
    }

    #[test]
    fn an_inserted_value_resolves_through_the_handle_it_returned() {
        let mut pool = SparsePool::<MeshHandle, u32>::new();

        let first = pool
            .insert(10)
            .expect("an insert inside the ceiling succeeded");
        let second = pool
            .insert(20)
            .expect("an insert inside the ceiling succeeded");

        assert_eq!(pool.get(first).copied(), Some(10));
        assert_eq!(pool.get(second).copied(), Some(20));
        assert_eq!(pool.len(), 2);
        assert!(!pool.is_empty());
    }

    #[test]
    fn a_removal_returns_the_old_value_and_a_second_removal_reports_nothing() {
        let mut pool = SparsePool::<MeshHandle, u32>::new();
        let first = pool
            .insert(10)
            .expect("an insert inside the ceiling succeeded");
        let second = pool
            .insert(20)
            .expect("an insert inside the ceiling succeeded");

        assert_eq!(pool.remove(first), Some(10));
        assert_eq!(pool.remove(first), None, "a second removal answered");
        assert_eq!(pool.len(), 1, "a second removal changed the count");
        assert_eq!(pool.get(first), None, "a removed handle still resolves");
        assert_eq!(
            pool.get(second).copied(),
            Some(20),
            "a removal disturbed a neighbor"
        );
    }

    #[test]
    fn every_operation_on_a_stale_handle_is_a_no_op() {
        let mut pool = SparsePool::<MeshHandle, u32>::new();
        let removed = pool
            .insert(0)
            .expect("an insert inside the ceiling succeeded");
        let live = pool
            .insert(1)
            .expect("an insert inside the ceiling succeeded");

        assert_eq!(pool.remove(removed), Some(0));

        // Every way a handle can name nothing, in one list.
        let stale = [
            removed,
            MeshHandle::from_parts(9, 0),
            MeshHandle::INVALID,
            MeshHandle::from_parts(live.index(), live.generation() + 1),
        ];
        let expected: Vec<(MeshHandle, u32)> = pool
            .iter()
            .map(|(handle, value)| (handle, *value))
            .collect();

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
                pool.iter()
                    .map(|(handle, value)| (handle, *value))
                    .collect::<Vec<_>>(),
                expected,
                "an operation on {handle:?} changed the contents"
            );
        }
    }

    #[test]
    fn a_freed_slot_mints_a_handle_distinct_from_the_one_just_removed() {
        let mut pool = SparsePool::<MeshHandle, u32>::new();
        let first = pool
            .insert(10)
            .expect("an insert inside the ceiling succeeded");

        assert_eq!(pool.remove(first), Some(10));

        let second = pool
            .insert(20)
            .expect("an insert inside the ceiling succeeded");

        assert_eq!(second.index(), first.index(), "the slot was not reused");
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
    fn generations_skip_the_reserved_top_value() {
        let mut pool = SparsePool::<MeshHandle, u32>::new();
        let mut handle = pool
            .insert(0)
            .expect("an insert inside the ceiling succeeded");
        let mut generations = Vec::new();

        // One index, freed and refilled until the count has to wrap.
        let mut value = 0;

        for _ in 0..0xFFF {
            assert_eq!(pool.remove(handle), Some(value), "a removal lost its value");

            value = 1;
            handle = pool
                .insert(value)
                .expect("an insert inside the ceiling succeeded");
            generations.push(handle.generation());
        }

        assert!(
            !generations.contains(&0xFFF),
            "a slot carried the generation reserved for the invalid handle"
        );
        assert_eq!(generations.first().copied(), Some(1));
        assert_eq!(
            generations.last().copied(),
            Some(0),
            "the count did not wrap"
        );
        assert_ne!(handle, MeshHandle::INVALID);
    }

    #[test]
    fn iteration_is_ascending_after_arbitrary_removals_and_slot_reuse() {
        let mut script = Lcg::new(0x5EED);
        let mut pool = SparsePool::<MeshHandle, u32>::new();
        let mut reference: BTreeMap<usize, (MeshHandle, u32)> = BTreeMap::new();
        let mut live: Vec<MeshHandle> = Vec::new();
        let mut next_value = 0;

        for _ in 0..2_000 {
            if live.is_empty() || script.below(3) != 0 {
                let value = next_value;
                next_value += 1;

                let handle = pool
                    .insert(value)
                    .expect("an insert inside the ceiling succeeded");

                assert!(
                    reference.insert(handle.index(), (handle, value)).is_none(),
                    "an insert landed on a live index"
                );
                live.push(handle);
            } else {
                let choice = script.below(live.len());
                let handle = live.swap_remove(choice);
                let expected = reference.remove(&handle.index()).expect("a live index");

                assert_eq!(
                    pool.remove(handle),
                    Some(expected.1),
                    "a removal lost its value"
                );
            }
        }

        assert!(pool.iter().count() > 1, "the script left nothing to order");
        assert_eq!(
            pool.iter()
                .map(|(handle, value)| (handle.index(), handle, *value))
                .collect::<Vec<_>>(),
            reference
                .iter()
                .map(|(index, (handle, value))| (*index, *handle, *value))
                .collect::<Vec<_>>(),
            "iteration did not follow ascending index order"
        );
    }

    #[test]
    fn a_burst_of_inserts_lands_on_a_contiguous_run_of_indices() {
        let mut pool = SparsePool::<MeshHandle, u32>::new();
        let mut indices = Vec::new();

        for value in 0..1_000 {
            indices.push(
                pool.insert(value)
                    .expect("an insert inside the ceiling succeeded")
                    .index(),
            );
        }

        assert_eq!(
            indices,
            (0..1_000).collect::<Vec<_>>(),
            "a burst was not contiguous"
        );
        assert_eq!(pool.len(), 1_000);
    }

    #[test]
    fn growth_keeps_every_outstanding_handle_resolving() {
        let mut pool = SparsePool::<MeshHandle, u32>::new();
        let first = pool
            .insert(0)
            .expect("an insert inside the ceiling succeeded");
        let mut last = first;

        // Past the first 4096-slot step, so at least one growth step happened underneath.
        for value in 1..5_000 {
            last = pool
                .insert(value)
                .expect("an insert inside the ceiling succeeded");
        }

        assert_eq!(
            last.index(),
            4_999,
            "growth left a gap in the address space"
        );
        assert_eq!(pool.len(), 5_000);
        assert_eq!(
            pool.get(first).copied(),
            Some(0),
            "a handle taken before a growth step stopped resolving"
        );
        assert_eq!(pool.get(last).copied(), Some(4_999));
    }

    #[test]
    fn an_insert_past_the_slot_space_reports_the_value_back() {
        let mut pool = SparsePool::<MeshHandle, u32>::new();

        let first = pool
            .insert(0)
            .expect("an insert inside the ceiling succeeded");

        for value in 1..MAX_SLOTS {
            pool.insert(value)
                .expect("an insert inside the ceiling succeeded");
        }

        assert_eq!(pool.len(), MAX_SLOTS as usize);

        // The one past the ceiling: the handle's 20-bit index field is spent, and a pool that
        // grew further would mint an index `from_parts` truncates away.
        assert_eq!(
            pool.insert(0),
            Err(0),
            "an insert past the ceiling did not hand the value back unchanged"
        );
        assert_eq!(
            pool.len(),
            MAX_SLOTS as usize,
            "a refused insert changed the count"
        );
        assert_eq!(
            pool.get(first).copied(),
            Some(0),
            "a refused insert disturbed a live value"
        );

        // The refusal is not terminal: freeing a slot lets the next insert succeed.
        assert_eq!(pool.remove(first), Some(0));
        let reused = pool
            .insert(7)
            .expect("an insert after a removal at the ceiling succeeded");

        assert_eq!(
            reused.index(),
            first.index(),
            "the freed slot was not reused"
        );
        assert_ne!(reused, first, "reuse minted the same handle");
        assert_eq!(pool.get(reused).copied(), Some(7));
        assert_eq!(
            pool.get(first),
            None,
            "the stale handle resolved into the new value"
        );
    }

    #[test]
    fn count_and_clear_behave_like_a_container() {
        let mut pool = SparsePool::<MeshHandle, u32>::new();

        assert!(pool.is_empty(), "a new pool is not empty");
        assert_eq!(pool.len(), 0);

        let first = pool
            .insert(10)
            .expect("an insert inside the ceiling succeeded");
        let second = pool
            .insert(20)
            .expect("an insert inside the ceiling succeeded");
        pool.insert(30)
            .expect("an insert inside the ceiling succeeded");

        assert_eq!(pool.len(), 3);
        assert_eq!(pool.remove(second), Some(20));
        assert_eq!(pool.len(), 2, "a hole was counted as a value");

        pool.clear();

        assert!(pool.is_empty(), "a cleared pool still holds values");
        assert_eq!(pool.len(), 0);
        assert_eq!(pool.iter().count(), 0, "a cleared pool still iterates");
        assert_eq!(
            pool.get(first),
            None,
            "a cleared pool still resolves a handle"
        );

        let third = pool
            .insert(40)
            .expect("an insert inside the ceiling succeeded");

        assert_ne!(
            third, first,
            "a cleared slot minted the generation it had before"
        );
        assert_eq!(pool.len(), 1);
    }

    #[test]
    fn a_removed_value_drops_once_a_hole_never_drops_and_the_container_drops_only_live_values() {
        let drops = Cell::new(0);

        {
            let mut pool = SparsePool::<MeshHandle, DropCounter<'_>>::new();
            let first = pool
                .insert(DropCounter::new(&drops, 0))
                .expect("an insert inside the ceiling succeeded");
            let second = pool
                .insert(DropCounter::new(&drops, 1))
                .expect("an insert inside the ceiling succeeded");
            pool.insert(DropCounter::new(&drops, 2))
                .expect("an insert inside the ceiling succeeded");

            let removed = pool.remove(second).expect("a live handle did not resolve");

            assert_eq!(removed.tag(), 1);
            assert_eq!(
                drops.get(),
                0,
                "a removed value dropped before it left the pool"
            );

            drop(removed);

            assert_eq!(drops.get(), 1, "a removed value did not drop exactly once");

            assert!(pool.remove(second).is_none(), "removing a hole answered");
            assert_eq!(drops.get(), 1, "a hole dropped something");

            let displaced = pool
                .replace(first, DropCounter::new(&drops, 10))
                .expect("a live handle did not resolve");

            assert_eq!(displaced.tag(), 0);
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
            assert!(pool.replace(second, DropCounter::new(&drops, 11)).is_none());
            assert_eq!(drops.get(), 3, "a stale replacement did not drop its value");

            assert_eq!(pool.len(), 2);
        }

        // Only the two live values were left to drop.
        assert_eq!(
            drops.get(),
            5,
            "the pool dropped more or fewer than its live values"
        );
    }

    #[test]
    fn iterating_a_reference_yields_each_live_value_with_its_handle() {
        let mut pool = SparsePool::<MeshHandle, u32>::new();
        let first = pool
            .insert(10)
            .expect("an insert inside the ceiling succeeded");
        let second = pool
            .insert(20)
            .expect("an insert inside the ceiling succeeded");
        let third = pool
            .insert(30)
            .expect("an insert inside the ceiling succeeded");

        assert_eq!(pool.remove(second), Some(20));

        assert_eq!(
            pool.iter()
                .map(|(handle, value)| (handle, *value))
                .collect::<Vec<_>>(),
            vec![(first, 10), (third, 30)],
            "iteration skipped, duplicated or misordered a slot"
        );

        for (handle, value) in &pool {
            assert_eq!(
                pool.get(handle).copied(),
                Some(*value),
                "a yielded handle did not resolve"
            );
        }

        let mut visited = Vec::new();

        for (handle, value) in &mut pool {
            *value += 1;
            visited.push(handle);
        }

        assert_eq!(visited, vec![first, third]);
        assert_eq!(
            pool.get(first).copied(),
            Some(11),
            "a mutation was not written through"
        );
        assert_eq!(pool.get(third).copied(), Some(31));

        let count = pool.iter_mut().map(|(_, value)| *value *= 2).count();

        assert_eq!(count, 2);
        assert_eq!(pool.get(first).copied(), Some(22));
        assert_eq!(SparsePool::<MeshHandle, u32>::new().iter().count(), 0);
    }

    #[test]
    fn replacing_keeps_the_handle_and_returns_the_displaced_value() {
        let mut pool = SparsePool::<MeshHandle, u32>::new();
        let first = pool
            .insert(10)
            .expect("an insert inside the ceiling succeeded");

        assert_eq!(pool.replace(first, 11), Some(10));
        assert_eq!(
            pool.get(first).copied(),
            Some(11),
            "a replacement invalidated the handle"
        );
        assert_eq!(pool.len(), 1);
    }

    #[test]
    fn draining_yields_every_live_value_with_its_handle_in_ascending_order() {
        let mut pool = SparsePool::<MeshHandle, u32>::new();
        let mut handles = Vec::new();

        for value in 0..6 {
            handles.push(
                pool.insert(value)
                    .expect("an insert inside the ceiling succeeded"),
            );
        }

        assert_eq!(pool.remove(handles[2]), Some(2), "a removal lost its value");
        assert_eq!(pool.remove(handles[4]), Some(4), "a removal lost its value");

        assert_eq!(
            pool.drain().collect::<Vec<_>>(),
            vec![
                (handles[0], 0),
                (handles[1], 1),
                (handles[3], 3),
                (handles[5], 5)
            ],
            "a drain skipped, mispaired or misordered a value"
        );
        assert!(pool.is_empty(), "a drained pool still holds values");
        assert_eq!(pool.len(), 0);
        assert_eq!(pool.iter().count(), 0, "a drained pool still iterates");

        for handle in handles {
            assert_eq!(
                pool.get(handle),
                None,
                "a drained pool still resolves a handle"
            );
        }
    }

    #[test]
    fn a_drain_frees_every_slot_and_stales_every_handle_it_took() {
        let mut pool = SparsePool::<MeshHandle, u32>::new();
        let first = pool
            .insert(10)
            .expect("an insert inside the ceiling succeeded");
        let second = pool
            .insert(20)
            .expect("an insert inside the ceiling succeeded");

        assert_eq!(
            pool.drain().collect::<Vec<_>>(),
            vec![(first, 10), (second, 20)]
        );

        let reused = pool
            .insert(30)
            .expect("an insert inside the ceiling succeeded");

        assert_eq!(
            reused.index(),
            first.index(),
            "a drained slot was not reused"
        );
        assert_ne!(
            reused, first,
            "a drained slot minted the generation it had before"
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
            let mut pool = SparsePool::<MeshHandle, DropCounter<'_>>::new();
            pool.insert(DropCounter::new(&drops, 0))
                .expect("an insert inside the ceiling succeeded");
            pool.insert(DropCounter::new(&drops, 1))
                .expect("an insert inside the ceiling succeeded");
            pool.insert(DropCounter::new(&drops, 2))
                .expect("an insert inside the ceiling succeeded");

            let mut drain = pool.drain();
            let (_, yielded) = drain.next().expect("a drain yielded nothing");

            assert_eq!(yielded.tag(), 0);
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
        let mut pool = SparsePool::<MeshHandle, String>::default();

        assert!(pool.is_empty());

        pool.insert("a value too large to print".to_owned())
            .expect("an insert inside the ceiling succeeded");

        let printed = format!("{pool:?}");

        assert!(
            printed.contains("SparsePool"),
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
