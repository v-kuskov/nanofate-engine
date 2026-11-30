//! Generational handles, and the storage that mints and keys them.
//!
//! A subsystem declares its own handle -- with [`decl_handle!`](crate::decl_handle), or by
//! implementing [`Handle`] by hand -- so one subsystem's handle is a compile error where
//! another's is expected, rather than an index that silently aliases a slot it never named.
//!
//! A handle is 32 bits: a 20-bit index in the low bits and a 12-bit generation above it.
//! `u32::MAX` is reserved as [`Handle::INVALID`], which is what `Default` yields, so a handle
//! field left unset names nothing and cannot match a live slot. Freeing a slot bumps its
//! generation, which stales the handle just removed; generations count `0..=0xFFE`, and only the
//! top index paired with the reserved top generation is all ones, which a live slot never stores.
//! After 4095 reuses of one index the count wraps and a very old handle can resolve again: a
//! documented hole, undefended, because no handle here outlives that many reuses.
//!
//! Containers take two parameters, the handle type and the content type -- `SparsePool<H: Handle, T>`
//! and its siblings -- so a caller chooses the declaration its storage is keyed by.
//!
//! Note: `from_parts` truncates to the documented widths and debug-asserts that index and
//! generation fit them, so an over-wide pair is caught in debug and cannot silently corrupt the
//! generation field in release.

use core::fmt;

// The free-slot allocator. Public: the containers own payload and generations, but a subsystem
// that keeps its own columns -- the ECS entity table does -- needs the same occupancy it uses.
mod bit_pool;

// The free-range allocator. Public and not `pub(crate)`: two crates suballocate one byte range with
// it, the RHI's memory heap and the renderer's geometry buffer, and neither owns the other.
mod allocator;

// Occupancy words, the ascending walk over them and the single-bit test: the bit pool, the
// sparse map and anything keying its own columns by a bit pool slot need exactly the same
// three things from a `u64` column.
mod bits;

pub use bits::Indices;

/// The fixtures the container tests below share: a handle declaration, a value that counts its
/// own drops, and the deterministic random source a scripted run draws on.
///
/// A binary that links this crate cannot see a `cfg(test)` module, so a fixture the integration
/// tests also want has to be declared twice.
#[cfg(test)]
pub(crate) mod test_support {
    use std::cell::Cell;

    use crate::decl_handle;

    decl_handle!(
        /// Stands in for the handle a mesh pool would mint.
        pub struct MeshHandle
    );

    /// A value that counts its own drops, so a test can prove a removal drops exactly once, a
    /// hole never drops, and dropping a container drops only its live items.
    #[derive(Debug)]
    pub struct DropCounter<'a> {
        drops: &'a Cell<usize>,
        tag: u32,
    }

    impl<'a> DropCounter<'a> {
        /// A value tagged with `tag`, reporting its drop into `drops`.
        pub fn new(drops: &'a Cell<usize>, tag: u32) -> Self {
            Self { drops, tag }
        }

        /// The number the value was built with, which is how a test tells two of them apart.
        pub fn tag(&self) -> u32 {
            self.tag
        }
    }

    impl Drop for DropCounter<'_> {
        fn drop(&mut self) {
            self.drops.set(self.drops.get() + 1);
        }
    }

    /// A 32-bit linear congruential generator with the Numerical Recipes constants, so a scripted
    /// test is deterministic and needs no dependency. The low bits are the weak ones, so callers
    /// take the high half.
    #[derive(Debug, Clone)]
    pub struct Lcg(u32);

    impl Lcg {
        /// A generator from `seed`; any value gives a full-period sequence.
        pub fn new(seed: u32) -> Self {
            Self(seed)
        }

        /// A value below `bound`, which must not be zero.
        pub fn below(&mut self, bound: usize) -> usize {
            assert!(bound > 0, "no value is below zero");

            (self.next_u32() >> 16) as usize % bound
        }

        /// The next value of the sequence.
        fn next_u32(&mut self) -> u32 {
            self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            self.0
        }
    }
}

pub mod dense_map;
pub mod dense_pool;
pub mod sparse_map;
pub mod sparse_pool;

pub use allocator::{Allocation, OffsetAllocator};
pub use bit_pool::BitPool;
pub use dense_map::DenseMap;
pub use dense_pool::DensePool;
pub use sparse_map::SparseMap;
pub use sparse_pool::SparsePool;

/// A distinct 32-bit generational handle, minted by one container and meaningful only to it.
///
/// The trait exists beside [`decl_handle!`](crate::decl_handle) so that a handle whose type is
/// already spoken for -- an ECS entity, say -- can join these containers without this module
/// knowing it.
///
/// The contract a hand-written implementation owes the containers: an [`index`](Handle::index)
/// below `2^INDEX_BITS`, and two widths that together fit the `u32` a handle is. That index width
/// is also a pool's ceiling: a pool grows to the field its handle declares and stops there, so it
/// never mints an index the handle would truncate into a narrower one.
pub trait Handle: Copy + Eq + core::hash::Hash + Default + 'static {
    /// Width of the low index field.
    const INDEX_BITS: u32 = 20;
    /// Width of the high generation field.
    const GENERATION_BITS: u32 = 12;
    /// The all-ones value, which no live slot can produce.
    const INVALID: Self;

    /// The low index bits, zero-extended.
    ///
    /// Must be below `2^INDEX_BITS`: every container counts on it, and a pool sizes its slot
    /// space from that width.
    fn index(self) -> usize;

    /// The high generation bits.
    fn generation(self) -> u32;

    /// Packs a pair, truncating each to its documented width.
    fn from_parts(index: usize, generation: u32) -> Self;
}

/// The top of the generation field: the all-ones value a live slot never carries, which is what
/// keeps a handle `INVALID` only for the reserved index and generation pair. Derived from the
/// width the handle declares rather than spelled out, so a hand-written handle moves it too.
pub(crate) const fn reserved_generation(generation_bits: u32) -> u32 {
    ((1u64 << generation_bits) - 1) as u32
}

/// The generation a slot carries after it is freed: one on, wrapping past the value the
/// handle's own generation width reserves.
pub(crate) const fn next_generation<H: Handle>(generation: u32) -> u32 {
    let next = generation + 1;

    if next == reserved_generation(H::GENERATION_BITS) {
        0
    } else {
        next
    }
}

/// The slot a handle names, if it names a live one: occupied, and carrying the generation the
/// handle was minted with. The generation comparison is the whole point of carrying one.
pub(crate) fn live_index<H: Handle>(
    slots: &BitPool,
    generations: &[u32],
    handle: H,
) -> Option<usize> {
    let index = handle.index();

    // A handle outside the address space, `INVALID`'s included, names nothing: this gates the
    // generation read below as well as the liveness question.
    if !slots.is_used(index) {
        return None;
    }

    if generations[index] != handle.generation() {
        return None;
    }

    Some(index)
}

/// Prints a container's type name and its count, which is all four of them claim: the contents
/// may be arbitrarily large, and a container of a non-`Debug` value still has to print.
pub(crate) fn debug_len(formatter: &mut fmt::Formatter<'_>, name: &str, len: usize) -> fmt::Result {
    formatter.debug_struct(name).field("len", &len).finish()
}

/// Declares a distinct handle type, `#[repr(transparent)]` over the `u32` the trait splits.
///
/// Accepts an optional visibility and doc attributes written before it:
///
/// ```
/// use containers::{Handle, decl_handle};
///
/// decl_handle!(
///     /// A handle a mesh pool mints.
///     pub struct MeshHandle
/// );
///
/// let handle = MeshHandle::from_parts(3, 1);
///
/// assert_eq!(handle.index(), 3);
/// assert_eq!(handle.generation(), 1);
/// assert_eq!(MeshHandle::default(), MeshHandle::INVALID);
/// ```
///
/// Each invocation is its own type, so one declaration's handle cannot stand in for another's:
///
/// ```compile_fail
/// use containers::decl_handle;
///
/// decl_handle!(pub struct MeshHandle);
/// decl_handle!(pub struct LightHandle);
///
/// fn draw(_: MeshHandle) {}
///
/// draw(LightHandle::default());
/// ```
#[macro_export]
macro_rules! decl_handle {
    ($(#[$attr:meta])* $vis:vis struct $name:ident) => {
        $(#[$attr])*
        #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
        #[repr(transparent)]
        $vis struct $name(u32);

        impl ::core::default::Default for $name {
            fn default() -> Self {
                <Self as $crate::Handle>::INVALID
            }
        }

        impl $crate::Handle for $name {
            const INVALID: Self = Self(u32::MAX);

            fn index(self) -> usize {
                (self.0 & ((1u32 << Self::INDEX_BITS) - 1)) as usize
            }

            fn generation(self) -> u32 {
                self.0 >> Self::INDEX_BITS
            }

            fn from_parts(index: usize, generation: u32) -> Self {
                // The widths are the declaration's own, so they are what the pair is checked
                // against: a pair that does not fit them would otherwise have its top bits
                // shifted out of the `u32` and land in the other field.
                debug_assert!(
                    Self::INDEX_BITS + Self::GENERATION_BITS <= u32::BITS,
                    "the declared widths do not fit the u32 a handle is"
                );
                debug_assert!(
                    (index as u64) < (1u64 << Self::INDEX_BITS),
                    "the index does not fit its declared width"
                );
                debug_assert!(
                    (generation as u64) < (1u64 << Self::GENERATION_BITS),
                    "the generation does not fit its declared width"
                );

                let index = index as u32 & ((1u32 << Self::INDEX_BITS) - 1);

                Self(generation << Self::INDEX_BITS | index)
            }
        }
    };
}
