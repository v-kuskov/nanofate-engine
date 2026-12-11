// SPDX-License-Identifier: GPL-3.0-or-later

//! One bit per slot, and the two things every container wants from those words.
//!
//! Occupancy is a run of `u64` words wherever it lives: the bit pool's two-level allocator and
//! the sparse map's flat bitmask differ in how they find a slot to fill, not in how they report
//! the slots already filled. So the single-bit test and the ascending walk over the set bits are
//! written once, here, rather than repeated per container.

/// Bits in one occupancy word.
pub(crate) const BITS: usize = u64::BITS as usize;

/// Whether `index`'s bit is set in `words`. An index the words do not address is not set, which
/// is what makes a handle past the addressable end name nothing.
pub(crate) fn is_set(words: &[u64], index: usize) -> bool {
    match words.get(index / BITS) {
        Some(word) => word & (1 << (index % BITS)) != 0,
        None => false,
    }
}

/// The set bits of a run of occupancy words, as ascending slot indices.
#[derive(Debug)]
pub struct Indices<'a> {
    /// The words, with their positions for the base index.
    words: core::iter::Enumerate<core::slice::Iter<'a, u64>>,
    /// The word being drained, with the bits left in it cleared as they are reported.
    bits: u64,
    /// The index the low bit of `bits` stands for.
    base: usize,
}

impl<'a> Indices<'a> {
    /// The set bits of `words`, ascending. Only the words are borrowed, so a walk can hold one
    /// beside a borrow of the payload those bits describe.
    pub fn new(words: &'a [u64]) -> Self {
        Self {
            words: words.iter().enumerate(),
            bits: 0,
            base: 0,
        }
    }
}

impl Iterator for Indices<'_> {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        loop {
            if self.bits != 0 {
                let bit = self.bits.trailing_zeros() as usize;
                self.bits &= self.bits - 1;

                return Some(self.base + bit);
            }

            let (word, bits) = self.words.next()?;

            self.bits = *bits;
            self.base = word * BITS;
        }
    }
}
