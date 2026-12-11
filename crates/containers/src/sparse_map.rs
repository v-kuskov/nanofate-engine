// SPDX-License-Identifier: GPL-3.0-or-later

//! A side table of values under handles the caller owns: keyed by index, never an authority.
//!
//! Nothing here mints a handle, reclaims one or touches a pool: the caller decides which
//! handle keys which value and takes it away again. So the map is a table, not an authority --
//! lookup is a single index, and the generation is deliberately not validated. Checking a
//! generation belongs to the pool that minted the handle; a map only maps.

use core::fmt;
use core::marker::PhantomData;
use core::mem::MaybeUninit;

use super::Handle;
use super::bits::{self, BITS, Indices};

/// Values under caller-supplied handles, iterated in ascending index order.
///
/// The map never mints a handle, never reclaims one and never contacts a pool, so a handle
/// here is only a key: an index into the columns, carried back out of a walk unchanged. Nothing
/// bumps a generation either, so the handle that placed a value places another one under the
/// same key once the caller has removed the first.
///
/// The columns are separate: the values in a `MaybeUninit` column, occupancy in a bitmask beside
/// it rather than a tag inside it, and the generation each slot's handle carried, which is what
/// a walk reproduces. The bitmask is the map's own rather than the pools' two-level one: a pool
/// grows at 4096 slots a step and stops at the handle's index field, while a map must address
/// every index a handle can carry, at whatever key the caller chooses.
pub struct SparseMap<H: Handle, T> {
    /// Occupancy, one bit per addressable index, so a walk is a scan of these words ascending.
    slots: Vec<u64>,
    /// The generation each occupied slot's handle carried, so a walk yields the caller's handle
    /// rather than one invented here.
    generations: Vec<u32>,
    /// The values, initialised only where `slots` says the slot is occupied.
    payload: Vec<MaybeUninit<T>>,
    /// The value count, kept so counting is a read rather than a popcount per word.
    len: usize,
    /// `H` is rebuilt from a stored index and generation, never kept as a handle. The fn pointer
    /// keeps the map `Send` and `Sync` whatever `H` grows.
    handle: PhantomData<fn() -> H>,
}

impl<H: Handle, T> SparseMap<H, T> {
    /// An empty map, addressing no slot until the first placement.
    pub fn new() -> Self {
        Self {
            slots: Vec::new(),
            generations: Vec::new(),
            payload: Vec::new(),
            len: 0,
            handle: PhantomData,
        }
    }

    /// Places `value` under `handle` and returns the value the caller had left there.
    ///
    /// The handle is the caller's, so nothing is minted and nothing is reclaimed: placing under
    /// a handle whose slot is already occupied replaces the value in place and leaves the count
    /// alone. The generation is not validated; see [`get`](Self::get).
    #[allow(
        unsafe_code,
        reason = "the occupancy bit read here is set only by this function, immediately before it writes the payload, so the slot it reads back is initialised and `&mut self` keeps it exclusive"
    )]
    pub fn insert(&mut self, handle: H, value: T) -> Option<T> {
        let index = handle.index();

        self.sync_columns(index);

        debug_assert!(
            index < self.payload.len(),
            "the payload does not address the slot"
        );

        let previous = if self.is_occupied(index) {
            // SAFETY: the occupancy bit is set, and only `insert` sets it, always immediately
            // before writing the payload; nothing else clears it before this read. So the entry
            // is initialised, and `&mut self` makes this the only access to it.
            Some(unsafe { self.payload[index].assume_init_read() })
        } else {
            self.slots[index / BITS] |= 1 << (index % BITS);
            self.len += 1;

            None
        };

        self.payload[index].write(value);
        self.generations[index] = handle.generation();

        previous
    }

    /// Takes the value under `handle`, leaving a hole; nothing there reports `None`.
    ///
    /// The generation is not validated; see [`get`](Self::get).
    #[allow(
        unsafe_code,
        reason = "the occupancy bit was checked above and is cleared only after the value moves out, so the entry read is initialised and nothing has aliased it"
    )]
    pub fn remove(&mut self, handle: H) -> Option<T> {
        let index = handle.index();

        if !self.is_occupied(index) {
            return None;
        }

        debug_assert!(
            index < self.payload.len(),
            "an occupied slot is outside the payload"
        );

        // SAFETY: the occupancy bit is set, and only `insert` sets it, always immediately
        // before writing the payload; nothing else clears the bit before this read. So the
        // entry is initialised, and `&mut self` makes this the only access to it.
        let value = unsafe { self.payload[index].assume_init_read() };

        // Freeing only after the move: the bit read above is the claim that the entry was live.
        // No generation is bumped, because this map never minted the handle it was handed.
        self.slots[index / BITS] &= !(1 << (index % BITS));
        self.len -= 1;

        Some(value)
    }

    /// The value under `handle`'s index, or `None` where the caller has left none.
    ///
    /// O(1): the index is the address, so there is no probe and nothing to compare. The
    /// generation is deliberately **not** validated, and that is the one place in this module
    /// where a handle that names nothing to its own pool still answers: a map is a fast table,
    /// not an authority, so a handle carrying the same index and any other generation returns
    /// whatever the caller left there. Generation checking is the minting pool's job, and only
    /// a caller that knows which pool minted the key can do it.
    #[allow(
        unsafe_code,
        reason = "the occupancy bit is set, so `insert` wrote this entry and nothing has moved it out; the shared borrow of the map keeps that true for the returned reference"
    )]
    pub fn get(&self, handle: H) -> Option<&T> {
        let index = handle.index();

        if !self.is_occupied(index) {
            return None;
        }

        debug_assert!(
            index < self.payload.len(),
            "an occupied slot is outside the payload"
        );

        // SAFETY: the bit is set, so `insert` wrote this entry and nothing has moved it out
        // since; the shared borrow of `self` holds every one of those facts still.
        Some(unsafe { self.payload[index].assume_init_ref() })
    }

    /// The value under `handle`'s index, mutably, or `None` where the caller has left none.
    ///
    /// The generation is not validated; see [`get`](Self::get).
    #[allow(
        unsafe_code,
        reason = "the occupancy bit is set, so the entry is initialised, and the exclusive borrow of the map makes the returned reference the only one"
    )]
    pub fn get_mut(&mut self, handle: H) -> Option<&mut T> {
        let index = handle.index();

        if !self.is_occupied(index) {
            return None;
        }

        debug_assert!(
            index < self.payload.len(),
            "an occupied slot is outside the payload"
        );

        // SAFETY: as `get`, and the exclusive borrow makes this the only reference to it.
        Some(unsafe { self.payload[index].assume_init_mut() })
    }

    /// How many values the map holds; holes are not counted.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether the map holds no value at all.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Drops every value and frees every slot, keeping the capacity already grown.
    #[allow(
        unsafe_code,
        reason = "the ascending walk reports only slots whose occupancy bit is set, so every entry it drops was written by `insert` and never moved out"
    )]
    pub fn clear(&mut self) {
        for index in Indices::new(&self.slots) {
            // SAFETY: the bit is set, so `insert` wrote this entry and nothing has moved it
            // out; `&mut self` makes dropping it the only access.
            unsafe { self.payload[index].assume_init_drop() };
        }

        self.slots.fill(0);
        self.len = 0;
    }

    /// Each value with its handle, taking both out of the map, in ascending index order.
    ///
    /// The map empties as the drain goes and is left empty with its capacity kept. No
    /// generation is bumped -- a map never minted the handles it was handed -- so a slot holds
    /// nothing until the caller places there again. Dropping the drain before it finishes drops
    /// the values it has not yielded yet and empties the map all the same.
    pub fn drain(&mut self) -> Drain<'_, H, T> {
        Drain {
            map: self,
            cursor: 0,
        }
    }

    /// Each value with its handle, in ascending index order.
    pub fn iter(&self) -> impl Iterator<Item = (H, &T)> + '_ {
        self.into_iter()
    }

    /// Each value with its handle, mutably, in ascending index order.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (H, &mut T)> + '_ {
        self.into_iter()
    }

    /// Whether `index` holds a value. An index the columns have not grown to holds none, which
    /// is what makes a handle the caller never placed name nothing.
    fn is_occupied(&self, index: usize) -> bool {
        bits::is_set(&self.slots, index)
    }

    /// Grows the three columns to address `index`, however far past the current end it is.
    fn sync_columns(&mut self, index: usize) {
        let needed = index + 1;

        if needed > self.payload.len() {
            self.payload.resize_with(needed, MaybeUninit::uninit);
            self.generations.resize(needed, 0);
            self.slots.resize(needed.div_ceil(BITS), 0);
        }

        debug_assert!(
            index < self.payload.len(),
            "the payload does not address the slot"
        );
        debug_assert!(
            index / BITS < self.slots.len(),
            "the occupancy column does not address the slot"
        );
    }
}

impl<H: Handle, T> Default for SparseMap<H, T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<H: Handle, T> Drop for SparseMap<H, T> {
    #[allow(
        unsafe_code,
        reason = "a live slot holds the value `insert` wrote and nothing moved it out, and the map is going away, so each entry is dropped exactly once"
    )]
    fn drop(&mut self) {
        for index in Indices::new(&self.slots) {
            // SAFETY: a live slot holds the value `insert` wrote and nothing moved out, and the
            // map is going away, so this is the last access to it. A hole is not reported, so a
            // hole is never dropped twice.
            unsafe { self.payload[index].assume_init_drop() };
        }
    }
}

impl<H: Handle, T> fmt::Debug for SparseMap<H, T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        super::debug_len(formatter, "SparseMap", self.len())
    }
}

impl<'a, H: Handle, T> IntoIterator for &'a SparseMap<H, T> {
    type Item = (H, &'a T);
    type IntoIter = Iter<'a, H, T>;

    fn into_iter(self) -> Self::IntoIter {
        Iter {
            slots: Indices::new(&self.slots),
            generations: &self.generations,
            payload: &self.payload,
            handle: PhantomData,
        }
    }
}

impl<'a, H: Handle, T> IntoIterator for &'a mut SparseMap<H, T> {
    type Item = (H, &'a mut T);
    type IntoIter = IterMut<'a, H, T>;

    fn into_iter(self) -> Self::IntoIter {
        IterMut {
            slots: Indices::new(&self.slots),
            generations: &self.generations,
            payload: &mut self.payload,
            handle: PhantomData,
        }
    }
}

/// The values of a [`SparseMap`] with their handles, ascending.
#[derive(Debug)]
pub struct Iter<'a, H: Handle, T> {
    slots: Indices<'a>,
    generations: &'a [u32],
    payload: &'a [MaybeUninit<T>],
    handle: PhantomData<fn() -> H>,
}

impl<'a, H: Handle, T> Iterator for Iter<'a, H, T> {
    type Item = (H, &'a T);

    #[allow(
        unsafe_code,
        reason = "`Indices` reports only slots whose occupancy bit is set, so the entry is initialised, and a shared reference claims no exclusivity"
    )]
    fn next(&mut self) -> Option<Self::Item> {
        let index = self.slots.next()?;
        let generations: &'a [u32] = self.generations;
        let payload: &'a [MaybeUninit<T>] = self.payload;

        // SAFETY: the bitmask reports only slots whose occupancy bit is set, which makes this
        // entry initialised; several shared references to it are the point of a shared
        // iterator, so no exclusivity is claimed.
        let value = unsafe { payload[index].assume_init_ref() };

        Some((H::from_parts(index, generations[index]), value))
    }
}

/// The values of a [`SparseMap`] with their handles, ascending and mutable.
///
/// One `&mut` per ascending index, each handed out exactly once: the pointer walk below is the
/// invariant this pair names, and the bitmask guarantees the rest.
#[derive(Debug)]
pub struct IterMut<'a, H: Handle, T> {
    slots: Indices<'a>,
    generations: &'a [u32],
    payload: &'a mut [MaybeUninit<T>],
    handle: PhantomData<fn() -> H>,
}

impl<'a, H: Handle, T> Iterator for IterMut<'a, H, T> {
    type Item = (H, &'a mut T);

    #[allow(
        unsafe_code,
        reason = "`Indices` reports each occupied index once in ascending order, so no two `&mut` alias and each entry is initialised"
    )]
    fn next(&mut self) -> Option<Self::Item> {
        let index = self.slots.next()?;
        let generations: &'a [u32] = self.generations;
        let base: *mut MaybeUninit<T> = self.payload.as_mut_ptr();

        // SAFETY: the bitmask yields each occupied slot exactly once, ascending, so this index
        // has not been handed out before and never will be again by this iterator; the entry is
        // initialised because its occupancy bit is set. One `&mut` per index, which is exactly
        // the disjointness `split_at_mut` would have to express here.
        let value = unsafe { (&mut *base.add(index)).assume_init_mut() };

        Some((H::from_parts(index, generations[index]), value))
    }
}

/// The values of a [`SparseMap`] with their handles, taken out of the map, ascending.
///
/// Every value leaves the map as its pair is yielded, so keys not yet yielded keep resolving to
/// their own values. Dropping the drain before it is finished drops the values it has not
/// yielded yet and empties the map all the same.
#[derive(Debug)]
pub struct Drain<'a, H: Handle, T> {
    map: &'a mut SparseMap<H, T>,
    /// The next index to look at: every slot below it is a hole or has been yielded already.
    cursor: usize,
}

impl<H: Handle, T> Iterator for Drain<'_, H, T> {
    type Item = (H, T);

    fn next(&mut self) -> Option<Self::Item> {
        while self.cursor < self.map.payload.len() {
            let index = self.cursor;

            self.cursor += 1;

            if !self.map.is_occupied(index) {
                continue;
            }

            // The handle is the caller's own, taken from the generation the slot was placed
            // under before the removal below takes the value out.
            let handle = H::from_parts(index, self.map.generations[index]);
            let value = self
                .map
                .remove(handle)
                .expect("an occupied slot did not resolve");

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
    //! A sparse map: values under handles the caller supplies, so the map never mints, never
    //! reclaims and never contacts a pool, lookup is index-only and deliberately not a generation
    //! check, and iteration is ascending.
    //!
    //! Every test here goes through the map's own methods: none reads the occupancy bitmask, so
    //! its shape is pinned by what it buys -- sparse keys addressing their own slots, a
    //! stale handle answering with the value the caller left behind, holes neither counted nor
    //! dropped, and a walk that follows ascending index however the script removed values.

    use std::cell::Cell;
    use std::collections::BTreeMap;

    use super::SparseMap;
    use crate::Handle;
    use crate::test_support::{DropCounter, Lcg, MeshHandle};

    #[test]
    fn a_value_is_placed_and_removed_under_the_handle_the_caller_supplies() {
        let mut map = SparseMap::<MeshHandle, u32>::new();
        let handle = MeshHandle::from_parts(3, 1);

        assert_eq!(
            map.insert(handle, 10),
            None,
            "a placement displaced a value"
        );
        assert_eq!(map.get(handle).copied(), Some(10));
        assert_eq!(
            map.get_mut(handle).copied(),
            Some(10),
            "lookup-mut answered another value"
        );

        assert_eq!(
            map.insert(handle, 11),
            Some(10),
            "placing again did not return the value left there"
        );
        assert_eq!(map.len(), 1, "placing again counted a second value");

        assert_eq!(map.remove(handle), Some(11));
        assert_eq!(map.remove(handle), None, "a second removal answered");
        assert_eq!(map.get(handle), None, "a removed handle still resolves");
        assert_eq!(map.len(), 0);
        assert!(map.is_empty());
    }

    #[test]
    fn lookup_is_index_only_and_the_generation_is_deliberately_not_validated() {
        let mut map = SparseMap::<MeshHandle, u32>::new();
        let placed = MeshHandle::from_parts(7, 4);

        map.insert(placed, 10);

        // The documented hole: same index, another generation. The map is a table, not an
        // authority, so it answers instead of reporting nothing.
        let stale = MeshHandle::from_parts(placed.index(), placed.generation() + 1);

        assert_eq!(
            map.get(stale).copied(),
            Some(10),
            "the map validated a generation it does not own"
        );
        assert_eq!(map.get_mut(stale).copied(), Some(10));

        // Placing through the stale handle lands in the same slot and hands back what was there.
        assert_eq!(
            map.insert(stale, 11),
            Some(10),
            "placing through a stale handle did not displace the value there"
        );
        assert_eq!(map.len(), 1);
        // And the handle a walk yields is the one the caller last supplied, not one invented here.
        assert_eq!(
            map.iter()
                .map(|(handle, value)| (handle, *value))
                .collect::<Vec<_>>(),
            vec![(stale, 11)],
            "iteration reported a handle the caller never supplied"
        );

        // Removal is by index too, so a stale handle takes the value away.
        assert_eq!(map.remove(placed), Some(11));
        assert!(map.is_empty());
    }

    #[test]
    fn a_handle_the_caller_never_placed_names_nothing() {
        let mut map = SparseMap::<MeshHandle, u32>::new();
        let placed = MeshHandle::from_parts(2, 0);

        map.insert(placed, 10);

        let never = [
            MeshHandle::from_parts(0, 0),
            MeshHandle::from_parts(1_024, 3),
            MeshHandle::from_parts(9, 0),
            MeshHandle::INVALID,
        ];

        for handle in never {
            assert_eq!(map.get(handle), None, "get on {handle:?} answered");
            assert_eq!(map.get_mut(handle), None, "get_mut on {handle:?} answered");
            assert_eq!(map.remove(handle), None, "remove on {handle:?} answered");
            assert_eq!(map.len(), 1, "an operation on {handle:?} changed the count");
        }

        assert_eq!(
            map.iter()
                .map(|(handle, value)| (handle, *value))
                .collect::<Vec<_>>(),
            vec![(placed, 10)],
            "an operation on a never-placed handle changed the contents"
        );
    }

    #[test]
    fn placement_neither_mints_nor_bumps_a_generation() {
        let mut map = SparseMap::<MeshHandle, u32>::new();
        let handle = MeshHandle::from_parts(5, 6);

        map.insert(handle, 10);
        assert_eq!(map.remove(handle), Some(10));

        // A pool would have moved this slot's generation on; the map has no authority to, so the
        // very same handle places a value again and resolves it.
        assert_eq!(map.insert(handle, 20), None);
        assert_eq!(
            map.get(handle).copied(),
            Some(20),
            "placing again minted a handle the caller did not supply"
        );
        assert_eq!(
            map.iter()
                .map(|(yielded, value)| (yielded, *value))
                .collect::<Vec<_>>(),
            vec![(handle, 20)],
            "the handle came back changed"
        );
    }

    #[test]
    fn handles_far_apart_address_their_own_slots() {
        let mut map = SparseMap::<MeshHandle, u32>::new();
        let first = MeshHandle::from_parts(0, 0);
        let middle = MeshHandle::from_parts(4_096, 0);
        let last = MeshHandle::from_parts(100_000, 0);

        for (handle, value) in [(last, 30), (first, 10), (middle, 20)] {
            assert_eq!(map.insert(handle, value), None);
        }

        assert_eq!(map.len(), 3);
        assert_eq!(
            map.iter()
                .map(|(handle, value)| (handle.index(), *value))
                .collect::<Vec<_>>(),
            vec![(0, 10), (4_096, 20), (100_000, 30)],
            "iteration did not follow ascending index"
        );
        assert_eq!(map.get(last).copied(), Some(30));
    }

    #[test]
    fn iteration_is_ascending_after_arbitrary_removal() {
        let mut script = Lcg::new(0x5EED);
        let mut map = SparseMap::<MeshHandle, u32>::new();
        let mut reference: BTreeMap<usize, (MeshHandle, u32)> = BTreeMap::new();
        let mut next_value = 0;

        // Keys drawn from a script rather than a counter, so slots are placed out of order, left
        // as holes and placed again -- what a side table sees when the caller owns the identity.
        for _ in 0..2_000 {
            let index = script.below(256);
            let handle = MeshHandle::from_parts(index, script.below(16) as u32);

            if script.below(3) != 0 {
                let value = next_value;
                next_value += 1;

                assert_eq!(
                    map.insert(handle, value),
                    reference
                        .insert(index, (handle, value))
                        .map(|(_, value)| value),
                    "a placement disagreed with the reference"
                );
            } else {
                assert_eq!(
                    map.remove(handle),
                    reference.remove(&index).map(|(_, value)| value),
                    "a removal disagreed with the reference"
                );
            }
        }

        assert!(map.len() > 1, "the script left nothing to order");
        assert_eq!(
            map.len(),
            reference.len(),
            "the count drifted from the reference"
        );
        assert_eq!(
            map.iter()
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
    fn count_and_clear_behave_like_a_container() {
        let mut map = SparseMap::<MeshHandle, u32>::new();

        assert!(map.is_empty(), "a new map is not empty");
        assert_eq!(map.len(), 0);

        let first = MeshHandle::from_parts(1, 1);
        let second = MeshHandle::from_parts(2, 1);

        map.insert(first, 10);
        map.insert(second, 20);
        map.insert(MeshHandle::from_parts(3, 1), 30);

        assert_eq!(map.len(), 3);
        assert_eq!(map.remove(second), Some(20));
        assert_eq!(map.len(), 2, "a hole was counted as a value");

        map.clear();

        assert!(map.is_empty(), "a cleared map still holds values");
        assert_eq!(map.len(), 0);
        assert_eq!(map.iter().count(), 0, "a cleared map still iterates");
        assert_eq!(
            map.get(first),
            None,
            "a cleared map still resolves a handle"
        );

        assert_eq!(
            map.insert(first, 40),
            None,
            "a cleared map left a value behind"
        );
        assert_eq!(map.len(), 1);
        assert_eq!(map.get(first).copied(), Some(40));
    }

    #[test]
    fn a_removal_and_a_replacement_drop_exactly_once_and_a_hole_never_drops() {
        let drops = Cell::new(0);

        {
            let mut map = SparseMap::<MeshHandle, DropCounter<'_>>::new();
            let first = MeshHandle::from_parts(1, 0);
            let second = MeshHandle::from_parts(2, 0);
            let third = MeshHandle::from_parts(3, 0);

            map.insert(first, DropCounter::new(&drops, 0));
            map.insert(second, DropCounter::new(&drops, 1));
            map.insert(third, DropCounter::new(&drops, 2));

            let removed = map.remove(second).expect("a placed handle did not resolve");

            assert_eq!(removed.tag(), 1);
            assert_eq!(drops.get(), 0, "a removal dropped the value it handed back");

            drop(removed);

            assert_eq!(drops.get(), 1, "a removed value did not drop exactly once");

            assert!(map.remove(second).is_none(), "removing a hole answered");
            assert!(map.get(second).is_none());
            assert_eq!(drops.get(), 1, "a hole dropped something");

            let displaced = map
                .insert(first, DropCounter::new(&drops, 10))
                .expect("a placed handle did not resolve");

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
        }

        // The two values still placed are the only ones left to drop.
        assert_eq!(
            drops.get(),
            4,
            "the map dropped more or fewer than its live values"
        );
    }

    #[test]
    fn clearing_drops_every_value_and_leaves_none_behind() {
        let drops = Cell::new(0);

        {
            let mut map = SparseMap::<MeshHandle, DropCounter<'_>>::new();
            let first = MeshHandle::from_parts(0, 2);
            let second = MeshHandle::from_parts(5, 2);

            map.insert(first, DropCounter::new(&drops, 0));

            let displaced = map.insert(second, DropCounter::new(&drops, 1));

            assert!(
                displaced.is_none(),
                "placing into a hole reported a displaced value"
            );
            assert_eq!(map.remove(second).map(|value| value.tag()), Some(1));
            assert_eq!(drops.get(), 1, "a removal did not drop exactly once");

            map.insert(second, DropCounter::new(&drops, 2));
            map.clear();

            assert_eq!(
                drops.get(),
                3,
                "a clear dropped more or fewer than the live values"
            );
            assert!(map.is_empty());
            assert_eq!(map.iter().count(), 0);
            assert!(map.get(first).is_none(), "a clear left a value behind");
            assert!(map.get(second).is_none());

            map.insert(first, DropCounter::new(&drops, 3));

            assert_eq!(map.len(), 1);
            assert_eq!(map.get(first).map(DropCounter::tag), Some(3));
        }

        assert_eq!(
            drops.get(),
            4,
            "the map dropped more or fewer than its live values"
        );
    }

    #[test]
    fn iterating_a_reference_yields_each_value_with_its_handle() {
        let mut map = SparseMap::<MeshHandle, u32>::new();
        let first = MeshHandle::from_parts(3, 1);
        let second = MeshHandle::from_parts(9, 2);
        let third = MeshHandle::from_parts(12, 3);

        map.insert(third, 30);
        map.insert(first, 10);
        map.insert(second, 20);
        map.remove(second);

        assert_eq!(
            map.iter()
                .map(|(handle, value)| (handle, *value))
                .collect::<Vec<_>>(),
            vec![(first, 10), (third, 30)],
            "iteration skipped, duplicated or misordered a slot"
        );

        for (handle, value) in &map {
            assert_eq!(
                map.get(handle).copied(),
                Some(*value),
                "a yielded handle did not resolve"
            );
        }

        let mut visited = Vec::new();

        for (handle, value) in &mut map {
            *value += 1;
            visited.push(handle);
        }

        assert_eq!(visited, vec![first, third]);
        assert_eq!(
            map.get(first).copied(),
            Some(11),
            "a mutation was not written through"
        );
        assert_eq!(map.get(third).copied(), Some(31));

        let count = map.iter_mut().map(|(_, value)| *value *= 2).count();

        assert_eq!(count, 2);
        assert_eq!(map.get(first).copied(), Some(22));
        assert_eq!(SparseMap::<MeshHandle, u32>::new().iter().count(), 0);
    }

    #[test]
    fn draining_yields_every_value_with_its_handle_in_ascending_index_order() {
        let mut map = SparseMap::<MeshHandle, u32>::new();
        let low = MeshHandle::from_parts(2, 5);
        let middle = MeshHandle::from_parts(1_000, 3);
        let high = MeshHandle::from_parts(100_000, 7);

        assert_eq!(map.insert(low, 10), None);
        assert_eq!(map.insert(middle, 20), None);
        assert_eq!(map.insert(high, 30), None);
        assert_eq!(map.remove(middle), Some(20), "a removal lost its value");

        assert_eq!(
            map.drain().collect::<Vec<_>>(),
            vec![(low, 10), (high, 30)],
            "a drain skipped, mispaired or misordered a value"
        );
        assert!(map.is_empty(), "a drained map still holds values");
        assert_eq!(map.len(), 0);
        assert_eq!(map.iter().count(), 0, "a drained map still iterates");

        for handle in [low, middle, high] {
            assert_eq!(
                map.get(handle),
                None,
                "a drained map still resolves a handle"
            );
        }
    }

    #[test]
    fn a_drain_leaves_every_slot_free_for_the_caller_to_place_again() {
        let mut map = SparseMap::<MeshHandle, u32>::new();
        let handle = MeshHandle::from_parts(3, 1);

        assert_eq!(map.insert(handle, 10), None);
        assert_eq!(map.drain().count(), 1);
        assert_eq!(map.get(handle), None, "a drained slot still resolves");

        assert_eq!(
            map.insert(handle, 20),
            None,
            "a drained slot still held a value"
        );
        assert_eq!(map.get(handle).copied(), Some(20));
        assert_eq!(map.len(), 1);
    }

    #[test]
    fn a_drain_dropped_early_still_empties_the_map_and_drops_the_rest() {
        let drops = Cell::new(0);

        {
            let mut map = SparseMap::<MeshHandle, DropCounter<'_>>::new();
            map.insert(MeshHandle::from_parts(0, 0), DropCounter::new(&drops, 0));
            map.insert(MeshHandle::from_parts(1, 0), DropCounter::new(&drops, 1));
            map.insert(MeshHandle::from_parts(2, 0), DropCounter::new(&drops, 2));

            let mut drain = map.drain();
            let (_, yielded) = drain.next().expect("a drain yielded nothing");

            assert_eq!(yielded.tag(), 0);
            assert_eq!(
                drops.get(),
                0,
                "a yielded value dropped before it left the drain"
            );

            drop(drain);

            assert!(map.is_empty(), "a dropped drain left values behind");
            assert_eq!(map.len(), 0);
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
        let mut map = SparseMap::<MeshHandle, String>::default();

        assert!(map.is_empty());

        map.insert(
            MeshHandle::from_parts(1, 0),
            "a value too large to print".to_owned(),
        );

        let printed = format!("{map:?}");

        assert!(
            printed.contains("SparseMap"),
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
