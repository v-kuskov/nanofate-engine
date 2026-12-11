// SPDX-License-Identifier: GPL-3.0-or-later

//! A side table of values under handles the caller owns, held in one contiguous array.
//!
//! The sparse map's contract, the dense map's layout: the same table that never mints a handle,
//! never reclaims one and never contacts a pool, with the values in a dense payload so the
//! caller can walk the whole of them as one slice. Lookup is by index only and validates
//! nothing -- the generation is deliberately ignored, because checking one belongs to the pool
//! that minted the handle and a map only maps.

use core::fmt;

use rayon::prelude::{
    IndexedParallelIterator, IntoParallelRefIterator, IntoParallelRefMutIterator, ParallelIterator,
};

use super::Handle;

/// The key an empty table slot carries. No caller's key reaches it: [`Handle::index`] is
/// documented to stay below `2^INDEX_BITS`, which for the built-in width leaves the top
/// `usize::MAX` well outside the key space.
const EMPTY_KEY: usize = usize::MAX;

/// The odd multiplier a key is widened by before the table masks it to a slot.
///
/// The golden-ratio constant Fibonacci hashing uses: a plain function of the key, so two runs
/// of the same script probe the same slots, and it spreads keys a bare mask would collapse onto
/// one slot -- sequential indices in a table far smaller than the 20-bit space they came from.
const MIX: u64 = 0x9E37_79B9_7F4A_7C15;

/// The smallest table the map grows to, so the first placements do not resize a slot at a time.
const MIN_SLOTS: usize = 8;

/// One slot of the key-to-position table: the key it holds and where that key's value sits.
///
/// The key is kept beside the position rather than implied by the table's order, which is what
/// a probe compares; a slot whose key is [`EMPTY_KEY`] holds nothing.
#[derive(Clone, Copy)]
struct Entry {
    key: usize,
    position: usize,
}

impl Entry {
    /// A slot holding neither a key nor a position.
    const EMPTY: Self = Self {
        key: EMPTY_KEY,
        position: 0,
    };
}

/// Values under caller-supplied handles, in one contiguous payload, in an unspecified order.
///
/// The map never mints a handle, never reclaims one and never contacts a pool, so a handle here
/// is only a key: an index the payload is looked up by, carried back out of a walk unchanged.
/// Nothing bumps a generation either, so the handle that placed a value places another one under
/// the same key once the caller has removed the first.
///
/// The columns are separate: the values in a dense payload, the handle of each position beside
/// it, and a key-to-position table that turns a key into its position. That table is
/// open-addressed rather than an array indexed by key -- the shape the dense pool can afford --
/// because a map must address every index a handle can carry, at whatever key the caller names,
/// without allocating a column per addressable key. Its probe order is a plain function of the
/// key, so nothing here varies between runs of the same script.
///
/// Lookup, placement and removal are expected O(1): the table is kept at most half full, so a
/// probe chain is a short expected constant rather than a function of the entry count.
///
/// Removing swap-moves the last entry into the vacated position and repairs the positions of
/// both the forgotten key and the moved one, all expected O(1). That repair keeps the payload
/// dense while every surviving handle still resolves to its own value; the order the payload is
/// left in is unspecified. [`as_slice`](Self::as_slice) is the whole payload, one slice whose
/// length is the entry count.
///
/// Every index a handle can carry is an ordinary key, [`Handle::INVALID`]'s included: a map
/// reserves nothing, because it validates nothing.
pub struct DenseMap<H: Handle, T> {
    /// The values, dense: this is the entry count and the whole column is a slice.
    payload: Vec<T>,
    /// The handle of the value at each position, which is what a walk yields and a removal
    /// repairs.
    handles: Vec<H>,
    /// Each key's current position, an open-addressed table of `EMPTY_KEY`-marked slots.
    table: Vec<Entry>,
}

impl<H: Handle, T> DenseMap<H, T> {
    /// An empty map, holding no value until the first placement.
    pub fn new() -> Self {
        Self {
            payload: Vec::new(),
            handles: Vec::new(),
            table: Vec::new(),
        }
    }

    /// Places `value` under `handle` and returns the value the caller had left there.
    ///
    /// The handle is the caller's, so nothing is minted and nothing is reclaimed: placing under
    /// a key that already holds a value replaces it where it sits and leaves the count alone.
    /// The generation is not validated; see [`get`](Self::get).
    pub fn insert(&mut self, handle: H, value: T) -> Option<T> {
        let key = handle.index();

        if let Some(position) = self.position(key) {
            // The value stays where it is and no position moves, which is what lets a caller
            // update a value without invalidating any handle it or anybody else holds.
            self.handles[position] = handle;

            return Some(core::mem::replace(&mut self.payload[position], value));
        }

        let position = self.payload.len();

        self.payload.push(value);
        self.handles.push(handle);

        self.record(key, position);

        None
    }

    /// Takes the value under `handle`, closing the gap behind it; nothing there reports `None`.
    ///
    /// The generation is not validated; see [`get`](Self::get).
    pub fn remove(&mut self, handle: H) -> Option<T> {
        let key = handle.index();
        let position = self.position(key)?;

        self.forget(key);

        let value = self.payload.swap_remove(position);

        self.handles.swap_remove(position);

        // The entry that was last now sits in the gap. Only the table knows that, and only
        // rewriting it keeps that entry's handle resolving to its new home.
        if position < self.handles.len() {
            let moved = self.handles[position];

            self.set_position(moved.index(), position);
        }

        Some(value)
    }

    /// The value under `handle`'s index, or `None` where the caller has left none.
    ///
    /// Expected O(1) at the load factor the table keeps -- at most half full, so a probe chain
    /// is a short expected constant -- plus one load of the payload. The generation is
    /// deliberately **not** validated, and that is the place in this module where
    /// a handle that names nothing to its own pool still answers: a map is a fast table, not an
    /// authority, so a handle carrying the same index and any other generation returns whatever
    /// the caller left there. Generation checking is the minting pool's job, and only a caller
    /// that knows which pool minted the key can do it.
    pub fn get(&self, handle: H) -> Option<&T> {
        let position = self.position(handle.index())?;

        Some(&self.payload[position])
    }

    /// The value under `handle`'s index, mutably, or `None` where the caller has left none.
    ///
    /// The generation is not validated; see [`get`](Self::get).
    pub fn get_mut(&mut self, handle: H) -> Option<&mut T> {
        let position = self.position(handle.index())?;

        Some(&mut self.payload[position])
    }

    /// The values as one contiguous slice whose length is the entry count, in an unspecified
    /// order.
    pub fn as_slice(&self) -> &[T] {
        &self.payload
    }

    /// The values as one contiguous slice, mutably, in an unspecified order.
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

    /// Each value with its handle, walked in parallel, in an unspecified order.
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

    /// Each value with its handle, mutably and in parallel, in an unspecified order.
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

    /// How many values the map holds.
    pub fn len(&self) -> usize {
        self.payload.len()
    }

    /// Whether the map holds no value at all.
    pub fn is_empty(&self) -> bool {
        self.payload.is_empty()
    }

    /// Drops every value and forgets every key, keeping the capacity already grown.
    pub fn clear(&mut self) {
        self.payload.clear();
        self.handles.clear();
        self.table.fill(Entry::EMPTY);
    }

    /// Each value with its handle, taking both out of the map, in an unspecified order.
    ///
    /// One [`remove`](Self::remove) per yielded pair, so every key not yet yielded keeps
    /// resolving to its own value. The map empties as the drain goes and is left empty with its
    /// capacity kept. Dropping the drain before it finishes drops the values it has not yielded
    /// yet and empties the map all the same.
    pub fn drain(&mut self) -> Drain<'_, H, T> {
        Drain { map: self }
    }

    /// Each value with its handle, in an unspecified order.
    pub fn iter(&self) -> impl Iterator<Item = (H, &T)> + '_ {
        self.into_iter()
    }

    /// Each value with its handle, mutably, in an unspecified order.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (H, &mut T)> + '_ {
        self.into_iter()
    }

    /// The payload position `key` names, or `None` where the table holds no entry for it.
    fn position(&self, key: usize) -> Option<usize> {
        self.slot_of(key).map(|slot| self.table[slot].position)
    }

    /// The table slot holding `key`, or `None` where no slot on its probe path does.
    fn slot_of(&self, key: usize) -> Option<usize> {
        if self.table.is_empty() {
            return None;
        }

        let mask = self.table.len() - 1;
        let mut slot = Self::home(self.table.len(), key);

        // Terminates because the table is kept at most half full, so every probe path meets a
        // free slot before it wraps onto itself.
        loop {
            let entry = self.table[slot];

            if entry.key == EMPTY_KEY {
                return None;
            }

            if entry.key == key {
                return Some(slot);
            }

            slot = (slot + 1) & mask;
        }
    }

    /// The slot `key` probes from: the golden-ratio mix, masked down to the table's width.
    ///
    /// A plain function of the key and the table length, so the probe order a given script
    /// produces is the same on every run.
    fn home(len: usize, key: usize) -> usize {
        ((key as u64).wrapping_mul(MIX) >> 32) as usize & (len - 1)
    }

    /// Records that `key` names `position`, growing the table first if it has filled up.
    fn record(&mut self, key: usize, position: usize) {
        debug_assert_ne!(
            key, EMPTY_KEY,
            "a key the table reads as an empty slot was recorded"
        );

        // Half full at most, so that a probe always meets a free slot before it wraps.
        while self.table.len() < 2 * self.payload.len() {
            let slots = if self.table.is_empty() {
                MIN_SLOTS
            } else {
                self.table.len() * 2
            };

            self.rehash(slots);
        }

        self.place(key, position);
    }

    /// Rebuilds the table at `slots` entries, re-probing every live key it held.
    ///
    /// The old slots are replayed in table order, so a rebuild of the same state lands on the
    /// same slots: growth is deterministic too, not only the steady state.
    fn rehash(&mut self, slots: usize) {
        let previous = core::mem::replace(&mut self.table, vec![Entry::EMPTY; slots]);

        for entry in previous {
            if entry.key != EMPTY_KEY {
                self.place(entry.key, entry.position);
            }
        }
    }

    /// Stores `key` at the first free slot on its probe path, which the load factor leaves one
    /// of.
    fn place(&mut self, key: usize, position: usize) {
        let mask = self.table.len() - 1;
        let mut slot = Self::home(self.table.len(), key);

        while self.table[slot].key != EMPTY_KEY {
            slot = (slot + 1) & mask;
        }

        self.table[slot] = Entry { key, position };
    }

    /// Forgets `key`, closing the probe chain it stood in.
    ///
    /// Backward-shift deletion: each entry the vacated slot was standing in for moves down into
    /// it, so no tombstone is left behind and every remaining key stays reachable by its own
    /// probe path.
    fn forget(&mut self, key: usize) {
        let mask = self.table.len() - 1;
        let Some(mut hole) = self.slot_of(key) else {
            return;
        };

        let mut next = (hole + 1) & mask;

        while self.table[next].key != EMPTY_KEY {
            let home = Self::home(self.table.len(), self.table[next].key);

            // Whether the entry at `next` has to stay beyond the hole: its probe path runs from
            // its home slot to `next`, and that path does not run through the hole.
            let stays = if hole <= next {
                hole < home && home <= next
            } else {
                hole < home || home <= next
            };

            if !stays {
                self.table[hole] = self.table[next];
                hole = next;
            }

            next = (next + 1) & mask;
        }

        self.table[hole] = Entry::EMPTY;
    }

    /// Points `key` at `position`, where a swap-remove has just moved its value.
    fn set_position(&mut self, key: usize, position: usize) {
        let slot = self.slot_of(key).expect("a live key left the table");

        self.table[slot].position = position;
    }
}

impl<H: Handle, T> Default for DenseMap<H, T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<H: Handle, T> fmt::Debug for DenseMap<H, T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        super::debug_len(formatter, "DenseMap", self.len())
    }
}

/// The values of a [`DenseMap`] with their handles.
pub type Iter<'a, H, T> =
    core::iter::Zip<core::iter::Copied<core::slice::Iter<'a, H>>, core::slice::Iter<'a, T>>;

/// The values of a [`DenseMap`] with their handles, mutably.
pub type IterMut<'a, H, T> =
    core::iter::Zip<core::iter::Copied<core::slice::Iter<'a, H>>, core::slice::IterMut<'a, T>>;

impl<'a, H: Handle, T> IntoIterator for &'a DenseMap<H, T> {
    type Item = (H, &'a T);
    type IntoIter = Iter<'a, H, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.handles.iter().copied().zip(self.payload.iter())
    }
}

impl<'a, H: Handle, T> IntoIterator for &'a mut DenseMap<H, T> {
    type Item = (H, &'a mut T);
    type IntoIter = IterMut<'a, H, T>;

    fn into_iter(self) -> Self::IntoIter {
        // The handle column and the payload are disjoint, so the borrow checker accepts the zip
        // without any unsafe claiming that they do not overlap.
        self.handles.iter().copied().zip(self.payload.iter_mut())
    }
}

/// The values of a [`DenseMap`] with their handles, taken out of the map.
///
/// Every value leaves the map as its pair is yielded, so keys not yet yielded keep resolving to
/// their own values. Dropping the drain before it is finished drops the values it has not
/// yielded yet and empties the map all the same.
#[derive(Debug)]
pub struct Drain<'a, H: Handle, T> {
    map: &'a mut DenseMap<H, T>,
}

impl<H: Handle, T> Iterator for Drain<'_, H, T> {
    type Item = (H, T);

    fn next(&mut self) -> Option<Self::Item> {
        // The last entry is the one a removal closes the gap behind, so a drain is one removal
        // per yield with no position left to repair.
        let handle = *self.map.handles.last()?;
        let value = self
            .map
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
    //! A dense map: the sparse map's contract over a payload that is one contiguous slice, so the
    //! whole of it is readable and mutable as a slice whose length is the entry count, lookup is
    //! index-only and deliberately not a generation check, a removal repairs the positions so every
    //! surviving handle still resolves to its own value, iteration reports each live entry exactly
    //! once, and the same walk runs in parallel through rayon -- sequentially and mutably, with each
    //! entry's handle beside it.
    //!
    //! Every test here goes through the map's own methods: none reads the key-to-position table,
    //! so its shape is pinned only by what it buys -- far-apart keys, a stale handle
    //! answering with the value the caller left behind, and positions staying correct across a
    //! deterministic script of interleaved placements and removals.

    use std::cell::Cell;
    use std::collections::BTreeMap;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::DenseMap;
    use crate::Handle;
    use crate::test_support::{DropCounter, Lcg, MeshHandle};
    use rayon::prelude::*;

    #[test]
    fn a_value_is_placed_and_removed_under_the_handle_the_caller_supplies() {
        let mut map = DenseMap::<MeshHandle, u32>::new();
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
        assert_eq!(
            map.as_slice(),
            &[11],
            "placing again did not replace the value in place"
        );

        assert_eq!(map.remove(handle), Some(11));
        assert_eq!(map.remove(handle), None, "a second removal answered");
        assert_eq!(map.get(handle), None, "a removed handle still resolves");
        assert_eq!(map.len(), 0);
        assert!(map.is_empty());
        assert!(
            map.as_slice().is_empty(),
            "a removed value stayed in the payload"
        );
    }

    #[test]
    fn lookup_is_index_only_and_the_generation_is_deliberately_not_validated() {
        let mut map = DenseMap::<MeshHandle, u32>::new();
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

        // Placing through the stale handle lands on the same key and hands back what was there.
        assert_eq!(
            map.insert(stale, 11),
            Some(10),
            "placing through a stale handle did not displace the value there"
        );
        assert_eq!(map.len(), 1);
        assert_eq!(
            map.as_slice(),
            &[11],
            "placing through a stale handle added a second slot"
        );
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
    fn the_payload_is_one_slice_whose_length_is_the_entry_count() {
        let mut map = DenseMap::<MeshHandle, u32>::new();
        let first = MeshHandle::from_parts(2, 0);
        let second = MeshHandle::from_parts(400, 0);
        let third = MeshHandle::from_parts(90_000, 0);

        assert!(map.as_slice().is_empty(), "a new map exposes a value");

        map.insert(third, 30);
        map.insert(first, 10);
        map.insert(second, 20);

        // Whatever order the placements left, the slice is exactly the live values and nothing else.
        assert_eq!(
            map.as_slice().len(),
            map.len(),
            "the slice length is not the entry count"
        );

        map.remove(first);

        let mut values = map.as_slice().to_vec();

        values.sort_unstable();

        assert_eq!(
            values,
            vec![20, 30],
            "the slice holds a value the map does not"
        );

        // A mutation through the slice writes through to the payload a lookup reads.
        for value in map.as_mut_slice() {
            *value += 100;
        }

        assert_eq!(map.get(second).copied(), Some(120));
        assert_eq!(map.get(third).copied(), Some(130));
        assert_eq!(
            map.get(first),
            None,
            "a mutation through the slice revived a removed key"
        );

        map.as_mut_slice()[0] = 7;
        let live: Vec<u32> = map.iter().map(|(_, value)| *value).collect();

        assert!(live.contains(&7), "a write through the slice was lost");
    }

    #[test]
    fn a_removal_repairs_every_surviving_handle_across_a_scripted_run() {
        let mut script = Lcg::new(0x00C0_FFEE);
        let mut map = DenseMap::<MeshHandle, u32>::new();
        let mut reference: BTreeMap<usize, (MeshHandle, u32)> = BTreeMap::new();
        let mut next_value = 0;

        // Keys drawn from a script rather than a counter, so values are placed out of order, moved
        // by swap-removes and placed again -- what a side table sees when the caller owns identity.
        for step in 0..2_000 {
            let index = script.below(512);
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

            assert_eq!(
                map.len(),
                reference.len(),
                "the count drifted from the reference"
            );

            // Every surviving handle still has to resolve to its own value, whatever the removal
            // just moved: that is the position repair, read back through `get`.
            if step % 50 == 0 {
                for (index, (handle, value)) in &reference {
                    assert_eq!(
                        map.get(*handle).copied(),
                        Some(*value),
                        "the handle for key {index} stopped resolving to its value"
                    );
                }
            }
        }

        assert!(map.len() > 1, "the script left nothing to check");

        let mut slice = map.as_slice().to_vec();
        let mut expected: Vec<u32> = reference.values().map(|(_, value)| *value).collect();

        slice.sort_unstable();
        expected.sort_unstable();

        assert_eq!(slice, expected, "the payload and the reference disagree");

        let mut yielded: Vec<(usize, MeshHandle, u32)> = map
            .iter()
            .map(|(handle, value)| (handle.index(), handle, *value))
            .collect();

        yielded.sort_unstable_by_key(|(index, _, _)| *index);

        assert_eq!(
            yielded,
            reference
                .iter()
                .map(|(index, (handle, value))| (*index, *handle, *value))
                .collect::<Vec<_>>(),
            "a walk paired a handle with somebody else's value"
        );
    }

    #[test]
    fn iteration_yields_each_live_entry_exactly_once() {
        let mut map = DenseMap::<MeshHandle, u32>::new();
        let handles: Vec<MeshHandle> = (0..8)
            .map(|index| MeshHandle::from_parts(index * 37, index as u32))
            .collect();

        for (index, handle) in handles.iter().enumerate() {
            map.insert(*handle, index as u32 * 10);
        }

        for handle in [handles[1], handles[4], handles[6]] {
            map.remove(handle);
        }

        let mut visited: Vec<MeshHandle> = map.iter().map(|(handle, _)| handle).collect();

        visited.sort_unstable();

        let mut expected = vec![handles[0], handles[2], handles[3], handles[5], handles[7]];

        expected.sort_unstable();

        assert_eq!(
            visited, expected,
            "a walk skipped, duplicated or invented an entry"
        );

        for (handle, value) in &map {
            assert_eq!(
                map.get(handle).copied(),
                Some(*value),
                "a yielded handle did not resolve to the value beside it"
            );
        }

        let count = map.iter_mut().map(|(_, value)| *value += 1).count();

        assert_eq!(
            count, 5,
            "a mutable walk visited the wrong number of entries"
        );

        let mut mutated: Vec<u32> = map.as_slice().to_vec();

        mutated.sort_unstable();
        assert_eq!(
            mutated,
            vec![1, 21, 31, 51, 71],
            "a mutable walk missed a value"
        );

        let mut second: Vec<MeshHandle> =
            (&mut map).into_iter().map(|(handle, _)| handle).collect();

        second.sort_unstable();
        assert_eq!(second, expected, "the by-reference walk disagreed");

        assert_eq!(DenseMap::<MeshHandle, u32>::new().iter().count(), 0);
    }

    #[test]
    fn handles_far_apart_in_the_index_space_resolve_to_their_own_values() {
        let mut map = DenseMap::<MeshHandle, u32>::new();
        // The whole 20-bit index space the caller can key by, not just the first few slots a direct
        // column would have addressed.
        let handles = [
            MeshHandle::from_parts(0, 0),
            MeshHandle::from_parts(4_096, 0),
            MeshHandle::from_parts(100_000, 0),
            MeshHandle::from_parts((1 << 20) - 1, 0),
        ];

        for (value, handle) in handles.iter().enumerate() {
            assert_eq!(map.insert(*handle, value as u32), None);
        }

        assert_eq!(map.len(), handles.len());

        for (value, handle) in handles.iter().enumerate() {
            assert_eq!(
                map.get(*handle).copied(),
                Some(value as u32),
                "a far key resolved to somebody else's value"
            );
        }

        assert_eq!(map.remove(handles[2]), Some(2));
        assert_eq!(map.get(handles[3]).copied(), Some(3));
        assert_eq!(
            map.as_slice().len(),
            3,
            "the slice did not follow the removal"
        );
    }

    #[test]
    fn a_handle_the_caller_never_placed_names_nothing() {
        let mut map = DenseMap::<MeshHandle, u32>::new();
        let placed = MeshHandle::from_parts(2, 0);

        map.insert(placed, 10);

        let never = [
            MeshHandle::from_parts(0, 0),
            MeshHandle::from_parts(1_024, 3),
            MeshHandle::from_parts(9, 0),
            MeshHandle::from_parts((1 << 20) - 1, 0),
            MeshHandle::INVALID,
        ];

        for handle in never {
            assert_eq!(map.get(handle), None, "get on {handle:?} answered");
            assert_eq!(map.get_mut(handle), None, "get_mut on {handle:?} answered");
            assert_eq!(map.remove(handle), None, "remove on {handle:?} answered");
            assert_eq!(map.len(), 1, "an operation on {handle:?} changed the count");
        }

        assert_eq!(map.as_slice(), &[10], "an absent key changed the payload");
    }

    #[test]
    fn placement_neither_mints_nor_bumps_a_generation() {
        let mut map = DenseMap::<MeshHandle, u32>::new();
        let handle = MeshHandle::from_parts(5, 6);

        map.insert(handle, 10);
        assert_eq!(map.remove(handle), Some(10));

        // A pool would have moved this key's generation on; the map has no authority to, so the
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
    fn count_and_clear_behave_like_a_container() {
        let mut map = DenseMap::<MeshHandle, u32>::new();

        assert!(map.is_empty(), "a new map is not empty");
        assert_eq!(map.len(), 0);

        let first = MeshHandle::from_parts(1, 1);
        let second = MeshHandle::from_parts(2, 1);
        let third = MeshHandle::from_parts(3, 1);

        map.insert(first, 10);
        map.insert(second, 20);
        map.insert(third, 30);

        assert_eq!(map.len(), 3);
        assert_eq!(map.remove(second), Some(20));
        assert_eq!(map.len(), 2, "a removal did not shrink the count");
        assert_eq!(map.as_slice().len(), 2);

        map.clear();

        assert!(map.is_empty(), "a cleared map still holds values");
        assert_eq!(map.len(), 0);
        assert_eq!(map.iter().count(), 0, "a cleared map still iterates");
        assert!(
            map.as_slice().is_empty(),
            "a cleared map still exposes values"
        );
        assert_eq!(map.get(first), None, "a cleared map still resolves a key");
        assert_eq!(map.get(third), None);

        assert_eq!(
            map.insert(first, 40),
            None,
            "a cleared map left a value behind"
        );
        assert_eq!(map.len(), 1);
        assert_eq!(map.get(first).copied(), Some(40));
        assert_eq!(
            map.insert(third, 50),
            None,
            "a cleared map left a key in the table"
        );
        assert_eq!(map.get(third).copied(), Some(50));
        assert_eq!(map.get(first).copied(), Some(40));
    }

    #[test]
    fn a_removal_and_a_replacement_drop_exactly_once() {
        let drops = Cell::new(0);

        {
            let mut map = DenseMap::<MeshHandle, DropCounter<'_>>::new();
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

            assert!(
                map.remove(second).is_none(),
                "removing an absent key answered"
            );
            assert!(map.get(second).is_none());
            assert_eq!(drops.get(), 1, "an absent key dropped something");
            assert_eq!(map.len(), 2, "an absent removal changed the count");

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
            let mut map = DenseMap::<MeshHandle, DropCounter<'_>>::new();
            let first = MeshHandle::from_parts(0, 2);
            let second = MeshHandle::from_parts(5, 2);

            map.insert(first, DropCounter::new(&drops, 0));
            map.insert(second, DropCounter::new(&drops, 1));
            map.insert(second, DropCounter::new(&drops, 2));

            assert_eq!(
                drops.get(),
                1,
                "placing over a key did not drop exactly the displaced value"
            );
            assert_eq!(map.len(), 2);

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
    fn debug_is_bounded_and_default_is_empty() {
        let mut map = DenseMap::<MeshHandle, String>::default();

        assert!(map.is_empty());

        map.insert(
            MeshHandle::from_parts(1, 0),
            "a value too large to print".to_owned(),
        );

        let printed = format!("{map:?}");

        assert!(
            printed.contains("DenseMap"),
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

    #[test]
    fn draining_yields_every_value_with_its_handle_exactly_once() {
        let mut map = DenseMap::<MeshHandle, u32>::new();
        let mut handles = Vec::new();

        for value in 0..6 {
            let handle = MeshHandle::from_parts(value as usize * 1_000, 0);

            assert_eq!(map.insert(handle, value), None);
            handles.push(handle);
        }

        assert_eq!(map.remove(handles[2]), Some(2), "a removal lost its value");

        let mut drained: Vec<(MeshHandle, u32)> = map.drain().collect();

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
        assert!(map.is_empty(), "a drained map still holds values");
        assert!(
            map.as_slice().is_empty(),
            "a drained map still holds a payload"
        );

        for handle in handles {
            assert_eq!(
                map.get(handle),
                None,
                "a drained map still resolves a handle"
            );
        }
    }

    #[test]
    fn a_drain_leaves_every_key_free_for_the_caller_to_place_again() {
        let mut map = DenseMap::<MeshHandle, u32>::new();
        let handle = MeshHandle::from_parts(3, 1);

        assert_eq!(map.insert(handle, 10), None);
        assert_eq!(map.drain().count(), 1);
        assert_eq!(map.get(handle), None, "a drained key still resolves");

        assert_eq!(
            map.insert(handle, 20),
            None,
            "a drained key still held a value"
        );
        assert_eq!(map.get(handle).copied(), Some(20));
        assert_eq!(map.len(), 1);
    }

    #[test]
    fn a_drain_dropped_early_still_empties_the_map_and_drops_the_rest() {
        let drops = Cell::new(0);

        {
            let mut map = DenseMap::<MeshHandle, DropCounter<'_>>::new();
            map.insert(MeshHandle::from_parts(0, 0), DropCounter::new(&drops, 0));
            map.insert(MeshHandle::from_parts(1, 0), DropCounter::new(&drops, 1));
            map.insert(MeshHandle::from_parts(2, 0), DropCounter::new(&drops, 2));

            let mut drain = map.drain();
            let (_, yielded) = drain.next().expect("a drain yielded nothing");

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

    /// A map holding `count` values under far-apart keys, plus the handles it was handed, so an
    /// expectation can be written down and every write checked against the entry it was meant for.
    fn filled(count: usize) -> (DenseMap<MeshHandle, u32>, Vec<MeshHandle>) {
        let mut map = DenseMap::new();
        let handles: Vec<MeshHandle> = (0..count)
            .map(|index| MeshHandle::from_parts(index * 37 + 1, 0))
            .collect();

        for (value, handle) in handles.iter().enumerate() {
            assert_eq!(map.insert(*handle, value as u32), None);
        }

        (map, handles)
    }

    #[test]
    fn a_parallel_map_filter_and_reduce_agree_with_the_sequential_walk() {
        let (map, _) = filled(1_000);

        let mut mapped: Vec<(MeshHandle, u32)> = map
            .par_iter()
            .map(|(handle, value)| (handle, value * 2))
            .collect();
        mapped.sort_unstable();

        let mut expected: Vec<(MeshHandle, u32)> = map
            .iter()
            .map(|(handle, value)| (handle, value * 2))
            .collect();
        expected.sort_unstable();

        assert_eq!(
            mapped, expected,
            "the parallel map disagreed with the sequential one"
        );

        // The pairing, checked through the map's own lookup rather than against another pass over
        // the same columns.
        for (handle, doubled) in mapped {
            assert_eq!(
                map.get(handle).copied().map(|value| value * 2),
                Some(doubled),
                "a handle travelled beside another entry's value"
            );
        }

        let parallel: u32 = map
            .par_iter()
            .filter(|(_, value)| **value % 3 == 0)
            .map(|(_, value)| *value)
            .reduce(|| 0, |left, right| left + right);
        let sequential: u32 = map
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
    fn a_parallel_mutable_pass_writes_the_payload_and_the_slice_sees_it() {
        let (mut map, handles) = filled(1_000);

        // The handle decides the value, so a write that landed on another entry would not match its
        // own handle afterwards.
        map.par_iter_mut()
            .for_each(|(handle, value)| *value = handle.index() as u32 + 1);

        let written = map.as_slice();

        assert_eq!(
            written.len(),
            map.len(),
            "the slice length is not the entry count"
        );
        assert_eq!(
            written.iter().sum::<u32>(),
            handles
                .iter()
                .map(|handle| handle.index() as u32 + 1)
                .sum::<u32>(),
            "the slice does not hold exactly the written values"
        );

        for handle in &handles {
            assert_eq!(
                map.get(*handle).copied(),
                Some(handle.index() as u32 + 1),
                "a parallel write landed on another entry"
            );
        }
    }

    #[test]
    fn a_parallel_walk_visits_every_entry_exactly_once() {
        let (mut map, handles) = filled(500);

        // Holes leave the payload dense while the key set is not, so a pass that visited by key
        // rather than by entry would show up here.
        for handle in handles.iter().step_by(3) {
            map.remove(*handle);
        }

        let visits = AtomicUsize::new(0);
        let mut seen: Vec<MeshHandle> = map
            .par_iter()
            .map(|(handle, _)| {
                visits.fetch_add(1, Ordering::Relaxed);

                handle
            })
            .collect();
        seen.sort_unstable();

        let mut live: Vec<MeshHandle> = map.iter().map(|(handle, _)| handle).collect();
        live.sort_unstable();

        assert_eq!(
            visits.load(Ordering::Relaxed),
            map.len(),
            "the parallel pass visited a different number of entries than the map holds"
        );
        assert_eq!(
            seen, live,
            "the parallel pass visited a different set of handles than sequential iteration"
        );

        let mutable = map
            .par_iter_mut()
            .map(|(_, value)| {
                *value += 1;

                1
            })
            .count();

        assert_eq!(
            mutable,
            map.len(),
            "the parallel mutable pass visited a different number of entries"
        );
    }

    #[test]
    fn parallel_iteration_over_an_empty_map_visits_nothing() {
        let mut map = DenseMap::<MeshHandle, u32>::new();

        assert_eq!(map.par_iter().count(), 0, "an empty map yielded entries");

        map.par_iter_mut()
            .for_each(|_| panic!("an empty map yielded a mutable entry"));
    }
}
