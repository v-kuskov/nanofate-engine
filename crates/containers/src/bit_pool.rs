//! The free-slot allocator: two levels of bitmask over one flat address space.
//!
//! Level 0 carries one bit per slot, set where the slot is occupied; level 1 carries one bit
//! per level-0 word, set where that word has no free slot. Finding the lowest free slot is
//! then two trailing-zero counts -- one on the inverted level-1 word, one on the inverted
//! level-0 word -- which is what makes a burst of allocations land contiguously and what
//! makes ascending iteration a scan of the same words.
//!
//! Capacity grows by appending exactly one level-1 word, and one level-1 word describes 64
//! level-0 words, so a growth step is 4096 slots and the level count stays at two however many
//! segments there are. There is no segment count cap: segments are appended until the address
//! space is full. By default the address space is the handle's own index field, because a pool
//! that grew past it would mint an index its handle truncates away; a caller that owns a
//! fixed-size payload asks for a narrower ceiling with `with_limit`.
//!
//! This is the only allocator the engine has: the containers beside it take their slot from
//! here, and so does a subsystem that owns its own payload, the ECS entity table included.
//! Occupancy is all this owns; the payload and the generation column belong to the caller.
//
//! The word arithmetic needs no `unsafe` -- every shift amount is a `trailing_zeros` result or
//! a `% u64::BITS` remainder, so each is under 64 by construction and no index can address a
//! word outside its own level.

use super::bits::{self, BITS, Indices};

/// Slots one growth step adds: one level-1 word covering 64 level-0 words of 64 slots.
const SLOTS_PER_STEP: usize = BITS * BITS;
/// Level-0 words one growth step appends.
const WORDS_PER_STEP: usize = SLOTS_PER_STEP / BITS;

/// Occupancy for one flat address space of slots, grown in 4096-slot steps.
///
/// A slot is either occupied or free, and allocation prefers the lowest free one, so a burst of
/// allocations lands on a contiguous run of indices and ascending iteration is a scan of the
/// same words. The pool addresses `2^index_bits` slots and not one more, which is the space a
/// handle keying it can name.
///
/// It owns no payload and no generation: a caller keys its own columns by the index this hands
/// out, and decides what freeing a slot means.
#[derive(Clone, Debug)]
pub struct BitPool {
    /// Level 0: one bit per slot, set where the slot is occupied.
    occupancy: Vec<u64>,
    /// Level 1: one bit per level-0 word, set where that word is entirely occupied.
    blocks: Vec<u64>,
    /// Occupied slots, kept so counting them is a read rather than a popcount per word.
    used: usize,
    /// Slots the index field addresses: the widest the pool may ever grow, so an index the keying
    /// handle would truncate away is never handed out.
    field: usize,
    /// Slots this pool may hold: `field` unless the caller asked for fewer.
    limit: usize,
}

impl BitPool {
    /// An empty pool addressing at most `2^index_bits` slots, which is the space the handle type
    /// keying it can name. Nothing is allocated until the first allocation.
    pub fn new(index_bits: u32) -> Self {
        // A width the platform's `usize` cannot shift is the whole address space.
        let field = 1usize.checked_shl(index_bits).unwrap_or(usize::MAX);

        Self {
            occupancy: Vec::new(),
            blocks: Vec::new(),
            used: 0,
            field,
            limit: field,
        }
    }

    /// The same pool, holding at most `limit` slots.
    ///
    /// The ceiling is the caller's and not the index field's, because a pool whose payload is
    /// sized off it -- a fixed device buffer, say -- must not grow past the slots that buffer
    /// holds.
    ///
    /// # Panics
    /// When `limit` is wider than the index field the handle can carry.
    pub fn with_limit(index_bits: u32, limit: usize) -> Self {
        let mut pool = Self::new(index_bits);

        assert!(
            limit <= pool.field,
            "a bit pool of {limit} slots asks for more than the {} its index field addresses",
            pool.field
        );

        pool.limit = limit;
        pool
    }

    /// Slots the pool can address right now, always a multiple of 4096.
    pub fn capacity(&self) -> usize {
        self.blocks.len() * SLOTS_PER_STEP
    }

    /// Slots currently occupied.
    pub fn len(&self) -> usize {
        self.used
    }

    /// Whether no slot is occupied. A cleared pool keeps the capacity it grew, so this stays
    /// true until the next allocation rather than reporting the memory reclaimed.
    pub fn is_empty(&self) -> bool {
        self.used == 0
    }

    /// Whether the slot at `index` is occupied. Anything outside the address space is free.
    pub fn is_used(&self, index: usize) -> bool {
        bits::is_set(&self.occupancy, index)
    }

    /// Marks the lowest free slot occupied and returns its index.
    ///
    /// # Panics
    /// When every slot the handle's index field can name is occupied: the operation panics
    /// rather than quietly failing, so exhaustion surfaces where it was made.
    pub fn allocate(&mut self) -> usize {
        let index = match self.lowest_free() {
            Some(index) => index,
            None => {
                self.grow();
                self.lowest_free().expect("a grown pool has a free slot")
            }
        };

        // A step is 4096 slots, so the last one can reach past a narrower index field: the free
        // slot found there is not one the keying handle can name.
        assert!(
            index < self.limit,
            "a bit pool holds at most {} slots",
            self.limit
        );

        debug_assert!(
            !self.is_used(index),
            "the lowest free slot was already occupied"
        );

        self.mark_used(index);

        index
    }

    /// Marks the slot at `index` occupied, growing the pool to reach it, and reports whether it
    /// was free.
    ///
    /// This is the allocation a caller uses when it does not choose the index -- adopting a
    /// handle minted elsewhere, say -- so the lowest-free preference does not apply here.
    ///
    /// # Panics
    /// When `index` is outside the handle's index field.
    pub fn allocate_at(&mut self, index: usize) -> bool {
        assert!(
            index < self.limit,
            "a bit pool holds at most {} slots",
            self.limit
        );

        while index >= self.capacity() {
            self.grow();
        }

        if self.is_used(index) {
            return false;
        }

        self.mark_used(index);

        true
    }

    /// Marks a slot free again, which is what makes its level-1 bit findable.
    pub fn free(&mut self, index: usize) {
        debug_assert!(self.is_used(index), "freed a slot that was not occupied");

        let word = index / BITS;

        self.occupancy[word] &= !(1 << (index % BITS));
        // The slot that just emptied leaves its word not full, so the level-1 bit is cleared
        // rather than re-derived: no test here, one write fewer.
        self.blocks[word / BITS] &= !(1 << (word % BITS));
        self.used -= 1;
    }

    /// Frees every slot but keeps the capacity already grown, so a cleared pool costs no
    /// allocation to refill.
    pub fn clear(&mut self) {
        self.occupancy.fill(0);
        self.blocks.fill(0);
        self.used = 0;
    }

    /// Every occupied slot, in ascending order.
    pub fn iter_used(&self) -> impl Iterator<Item = usize> + '_ {
        self.indices()
    }

    /// The same walk as [`BitPool::iter_used`], named: a caller that keeps the iterator in a
    /// field needs the concrete type.
    pub fn iter_indices(&self) -> Indices<'_> {
        self.indices()
    }

    /// Every occupied slot in ascending order, as the concrete iterator the pools keep in their
    /// own `Iter` fields. The public `iter_used` is the same walk without naming the type.
    pub(crate) fn indices(&self) -> Indices<'_> {
        Indices::new(&self.occupancy)
    }

    /// Sets the bit for `index` and keeps the level-1 word above it in step.
    ///
    /// The caller has already checked that the slot is free and addressable, which is the only
    /// reason this is not the whole of `allocate`.
    fn mark_used(&mut self, index: usize) {
        let word = index / BITS;

        self.occupancy[word] |= 1 << (index % BITS);

        if self.occupancy[word] == u64::MAX {
            self.blocks[word / BITS] |= 1 << (word % BITS);
        }

        self.used += 1;
    }

    /// The lowest free slot, or nothing when every addressable slot is occupied.
    fn lowest_free(&self) -> Option<usize> {
        for (step, blocks) in self.blocks.iter().enumerate() {
            if *blocks == u64::MAX {
                continue;
            }

            let block = (!*blocks).trailing_zeros() as usize;
            let word = step * BITS + block;
            let free = !self.occupancy[word];

            debug_assert!(
                free != 0,
                "a level-1 bit said a level-0 word has room under a full word"
            );

            // A level-1 bit that disagrees with its own level-0 word breaks this pool's
            // invariant, so the release path names no slot rather than inventing one.
            if free == 0 {
                return None;
            }

            return Some(word * BITS + free.trailing_zeros() as usize);
        }

        None
    }

    /// Appends one growth step: a level-1 word and the 64 level-0 words it describes.
    fn grow(&mut self) {
        assert!(
            self.capacity() < self.limit,
            "a bit pool holds at most {} slots",
            self.limit
        );

        self.blocks.push(0);
        self.occupancy
            .resize(self.occupancy.len() + WORDS_PER_STEP, 0);
    }
}

#[cfg(test)]
mod test {
    use super::{BitPool, SLOTS_PER_STEP, WORDS_PER_STEP};

    /// Four steps of slots, small enough that a test can fill them and wide enough that growth
    /// has somewhere to go.
    const FOUR_STEPS_BITS: u32 = 14;

    /// Growth is in 4096-slot steps and in nothing finer, one level-1 word per step, so the
    /// level count is two and stays two however many steps there are. Only the columns can show
    /// that, and no caller sees them.
    #[test]
    fn each_growth_step_adds_exactly_one_level_one_word() {
        let mut pool = BitPool::new(FOUR_STEPS_BITS);

        assert_eq!(pool.capacity(), 0, "a new pool addresses slots");

        let mut allocated = 0;

        for step in 1..=4 {
            // Fill the step exactly; the allocation that no longer fits is what grows the pool,
            // so each step's fill is the proof that growth happened at the step and nowhere else.
            while allocated < step * SLOTS_PER_STEP {
                assert_eq!(
                    pool.allocate(),
                    allocated,
                    "allocation did not take the lowest free slot"
                );
                allocated += 1;
            }

            assert_eq!(
                pool.capacity(),
                step * SLOTS_PER_STEP,
                "a growth step was not exactly 4096 slots"
            );
            assert_eq!(
                pool.blocks.len(),
                step,
                "a growth step added more than one level-1 word"
            );
            assert_eq!(
                pool.occupancy.len(),
                step * WORDS_PER_STEP,
                "a growth step added more than one step's level-0 words"
            );
            assert_eq!(
                pool.len(),
                step * SLOTS_PER_STEP,
                "the occupied count drifted from the slots allocated"
            );
        }
    }

    /// The ceiling is the handle's index field and nothing else: the same pool raised to a wider
    /// field keeps growing, where a segment count typed in would have stopped it.
    #[test]
    fn a_wider_index_field_grows_further() {
        let mut narrow = BitPool::new(FOUR_STEPS_BITS);

        for _ in 0..4 * SLOTS_PER_STEP {
            narrow.allocate();
        }

        assert_eq!(narrow.capacity(), 1 << FOUR_STEPS_BITS);

        let mut wide = BitPool::new(FOUR_STEPS_BITS + 2);

        for _ in 0..6 * SLOTS_PER_STEP {
            wide.allocate();
        }

        assert_eq!(
            wide.capacity(),
            6 * SLOTS_PER_STEP,
            "a wider index field did not grow past the narrow one's ceiling"
        );
    }

    /// Nothing is ever allocated outside the field the pool was built for, which is what keeps a
    /// handle from truncating an index away.
    #[test]
    #[should_panic(expected = "a bit pool holds at most 16384 slots")]
    fn a_growth_step_past_the_index_field_panics() {
        let mut pool = BitPool::new(FOUR_STEPS_BITS);

        for _ in 0..(1 << FOUR_STEPS_BITS) {
            pool.allocate();
        }

        pool.allocate();
    }

    /// A ceiling the caller states stops the pool before the index field does, and the slots the
    /// field still addresses are never handed out: a payload sized off the ceiling stays reachable.
    #[test]
    #[should_panic(expected = "a bit pool holds at most 1000 slots")]
    fn a_stated_ceiling_stops_the_pool_before_the_index_field() {
        let mut pool = BitPool::with_limit(FOUR_STEPS_BITS, 1_000);

        for _ in 0..1_000 {
            pool.allocate();
        }

        pool.allocate();
    }

    /// The largest ceiling a caller may state is the index field itself, so a pool built with it
    /// is the pool `new` builds.
    #[test]
    #[should_panic(expected = "asks for more than the 16384 its index field addresses")]
    fn a_ceiling_wider_than_the_index_field_is_refused() {
        BitPool::with_limit(FOUR_STEPS_BITS, (1 << FOUR_STEPS_BITS) + 1);
    }

    /// A field narrower than one 4096-slot step stops at the field, not at the step: the growth
    /// that fit the step would otherwise hand out an index the handle cannot carry.
    #[test]
    #[should_panic(expected = "a bit pool holds at most 2048 slots")]
    fn a_field_narrower_than_one_step_stops_at_the_field() {
        let mut pool = BitPool::new(11);

        for _ in 0..2_048 {
            pool.allocate();
        }

        pool.allocate();
    }
}
