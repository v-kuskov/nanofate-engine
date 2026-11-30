//! Suballocation of one byte range by the design's two-level segregated fit.
//!
//! The metadata lives here and the range is only a size, so this file holds no page, no Vulkan and no
//! `unsafe`: its cases run on any machine, with no device.
//!
//! Public, because two crates name one free list and neither owns the other: the RHI's memory heap
//! suballocates its pages with it, and the renderer's geometry buffer suballocates its own range.

/// The first level: one bit per top bin, so one `leading_zeros` finds the next non-empty octave.
const TOP_BIN_COUNT: usize = 32;
/// The second level: 8 leaf bins per top bin, one class per octave step.
const LEAF_BINS_PER_TOP: u32 = 8;
const LEAF_BIN_COUNT: usize = 256;
const TOP_SHIFT: u32 = 3;
const LEAF_MASK: u32 = LEAF_BINS_PER_TOP - 1;
/// The size class is an 8-bit float: a 3-bit mantissa under a 5-bit exponent.
const MANTISSA_BITS: u32 = 3;
const MANTISSA_VALUE: u32 = 1 << MANTISSA_BITS;
const MANTISSA_MASK: u32 = MANTISSA_VALUE - 1;
/// Not an index and not a bit: the node vector never grows to `u32::MAX`.
const NONE: u32 = u32::MAX;

/// One contiguous range, either handed out or on a free list. Nodes are found by index, never by pointer.
#[derive(Clone, Copy)]
struct Node {
    offset: u32,
    size: u32,
    bin_prev: u32,
    bin_next: u32,
    prev: u32,
    next: u32,
    used: bool,
}

impl Node {
    const fn vacant(offset: u32, size: u32) -> Self {
        Self {
            offset,
            size,
            bin_prev: NONE,
            bin_next: NONE,
            prev: NONE,
            next: NONE,
            used: false,
        }
    }
}

/// What one `allocate` handed out: where it starts, how much of it the caller owns, and what `free` needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Allocation {
    offset: u32,
    size: u32,
    node: u32,
}

impl Allocation {
    /// The first byte of the range.
    pub const fn offset(self) -> u32 {
        self.offset
    }

    /// The bytes the caller owns: exactly what it asked for, never the size class it landed in.
    pub const fn size(self) -> u32 {
        self.size
    }
}

/// A pure offset allocator over `size` bytes. It owns no memory: it describes where things would go.
pub struct OffsetAllocator {
    free_bytes: u32,
    used_top: u32,
    used_bins: [u32; TOP_BIN_COUNT],
    bin_heads: [u32; LEAF_BIN_COUNT],
    nodes: Vec<Node>,
    free_nodes: Vec<u32>,
}

impl OffsetAllocator {
    /// A range that starts entirely free, as one node in the class its whole size belongs to.
    pub fn new(size: u32) -> Self {
        let mut allocator = Self {
            free_bytes: 0,
            used_top: 0,
            used_bins: [0; TOP_BIN_COUNT],
            bin_heads: [NONE; LEAF_BIN_COUNT],
            nodes: Vec::new(),
            free_nodes: Vec::new(),
        };
        allocator.insert_into_bin(0, size);
        allocator
    }

    /// The smallest class that fits the request, or `None` when no class that fits holds a node.
    pub fn allocate(&mut self, size: u32) -> Option<Allocation> {
        // A zero-byte node would sit in bin 0 forever and never merge into anything.
        if size == 0 {
            return None;
        }

        let (bin, index) = self.find_fitting(size)?;

        let node = self.nodes[index as usize];
        // Unlink it from `bin` wherever it sits, because the node a request takes is the lowest one
        // that fits and that can be behind the list's too-small head.
        if node.bin_prev != NONE {
            self.nodes[node.bin_prev as usize].bin_next = node.bin_next;
        } else {
            self.bin_heads[bin as usize] = node.bin_next;
        }
        if node.bin_next != NONE {
            self.nodes[node.bin_next as usize].bin_prev = node.bin_prev;
        }
        if self.bin_heads[bin as usize] == NONE {
            self.unmark_bin(bin);
        }
        self.nodes[index as usize].size = size;
        self.nodes[index as usize].used = true;
        self.free_bytes -= node.size;

        // The rest of the node returns to the free list as its own node, so no class remainder is lost.
        let remainder = node.size - size;
        if remainder > 0 {
            let split = self.insert_into_bin(node.offset + size, remainder);
            if node.next != NONE {
                self.nodes[node.next as usize].prev = split;
            }
            self.nodes[split as usize].prev = index;
            self.nodes[split as usize].next = node.next;
            self.nodes[index as usize].next = split;
        }

        Some(Allocation {
            offset: node.offset,
            size,
            node: index,
        })
    }

    /// Return a range and coalesce it with a free neighbour on either side, so neighbours never stay split.
    pub fn free(&mut self, allocation: Allocation) {
        let index = allocation.node;
        debug_assert!(
            self.nodes[index as usize].used,
            "the range was already free"
        );

        let mut offset = self.nodes[index as usize].offset;
        let mut size = self.nodes[index as usize].size;

        let prev = self.nodes[index as usize].prev;
        if prev != NONE && !self.nodes[prev as usize].used {
            offset = self.nodes[prev as usize].offset;
            size += self.nodes[prev as usize].size;
            self.remove_from_bin(prev);
            self.nodes[index as usize].prev = self.nodes[prev as usize].prev;
        }

        let next = self.nodes[index as usize].next;
        if next != NONE && !self.nodes[next as usize].used {
            size += self.nodes[next as usize].size;
            self.remove_from_bin(next);
            self.nodes[index as usize].next = self.nodes[next as usize].next;
        }

        let prev = self.nodes[index as usize].prev;
        let next = self.nodes[index as usize].next;
        self.free_nodes.push(index);

        let merged = self.insert_into_bin(offset, size);
        if next != NONE {
            self.nodes[merged as usize].next = next;
            self.nodes[next as usize].prev = merged;
        }
        if prev != NONE {
            self.nodes[merged as usize].prev = prev;
            self.nodes[prev as usize].next = merged;
        }
    }

    /// The bytes no live allocation holds, so a caller can see that nothing was stranded.
    pub const fn free_bytes(&self) -> u32 {
        self.free_bytes
    }

    /// The class and node index of a free node that holds `size` bytes, preferring the smallest
    /// class so the request lands in the tightest hole. `None` when no node is large enough.
    ///
    /// A node is filed under the class its own size falls in, rounded down, and one class spans many
    /// sizes: tails of 100 and of 127 bytes share one list. So the class a request belongs to can
    /// hold only nodes a few bytes short of it. Every class from `class_ceiling` upwards holds only
    /// nodes that fit, so the walk stops at the first fit and at most spans two classes.
    fn find_fitting(&self, size: u32) -> Option<(u32, u32)> {
        let ceiling = class_ceiling(size);
        let mut bin = class_floor(size);
        loop {
            let top = bin >> TOP_SHIFT;
            let found = lowest_bin_at_or_after(self.used_bins[top as usize], bin & LEAF_MASK);
            if found == NONE {
                // Nothing left in this octave, so take the lowest leaf of the next non-empty one.
                let next = lowest_bin_at_or_after(self.used_top, top + 1);
                if next == NONE {
                    return None;
                }
                bin = (next << TOP_SHIFT) | self.used_bins[next as usize].trailing_zeros();
            } else {
                bin = (top << TOP_SHIFT) | found;
            }

            let index = self.bin_heads[bin as usize];
            // Past the request's own class every node is at least `size`, so the head is the answer.
            // Inside it one class spans many sizes and the head can be the smallest, so the list is
            // walked: taking the head alone refuses a request the range can serve.
            if bin >= ceiling {
                return Some((bin, index));
            }
            let mut candidate = index;
            while candidate != NONE {
                if self.nodes[candidate as usize].size >= size {
                    return Some((bin, candidate));
                }
                candidate = self.nodes[candidate as usize].bin_next;
            }
            bin += 1;
        }
    }

    /// Push a node onto the head of its class's list and set the two bits that make the class findable.
    fn insert_into_bin(&mut self, offset: u32, size: u32) -> u32 {
        let bin = class_floor(size);
        let index = self.take_node(offset, size);
        let head = self.bin_heads[bin as usize];
        if head == NONE {
            self.mark_bin(bin);
        }
        self.nodes[index as usize].bin_next = head;
        if head != NONE {
            self.nodes[head as usize].bin_prev = index;
        }
        self.bin_heads[bin as usize] = index;
        self.free_bytes += size;
        index
    }

    /// Unlink a free node from its class's list, clearing the class's bits when it was the last one.
    fn remove_from_bin(&mut self, index: u32) {
        let node = self.nodes[index as usize];
        if node.bin_prev != NONE {
            self.nodes[node.bin_prev as usize].bin_next = node.bin_next;
        } else {
            let bin = class_floor(node.size);
            self.bin_heads[bin as usize] = node.bin_next;
            if node.bin_next == NONE {
                self.unmark_bin(bin);
            }
        }
        if node.bin_next != NONE {
            self.nodes[node.bin_next as usize].bin_prev = node.bin_prev;
        }
        self.free_nodes.push(index);
        self.free_bytes -= node.size;
    }

    /// A recycled node index keeps the vector bounded, so an alloc/free loop never grows the metadata.
    fn take_node(&mut self, offset: u32, size: u32) -> u32 {
        match self.free_nodes.pop() {
            Some(index) => {
                self.nodes[index as usize] = Node::vacant(offset, size);
                index
            }
            None => {
                self.nodes.push(Node::vacant(offset, size));
                (self.nodes.len() - 1) as u32
            }
        }
    }

    fn mark_bin(&mut self, bin: u32) {
        self.used_bins[(bin >> TOP_SHIFT) as usize] |= 1 << (bin & LEAF_MASK);
        self.used_top |= 1 << (bin >> TOP_SHIFT);
    }

    fn unmark_bin(&mut self, bin: u32) {
        let top = (bin >> TOP_SHIFT) as usize;
        self.used_bins[top] &= !(1 << (bin & LEAF_MASK));
        if self.used_bins[top] == 0 {
            self.used_top &= !(1 << (bin >> TOP_SHIFT));
        }
    }
}

/// The lowest set bit at or after `start`, or `NONE`: one `trailing_zeros` over the masked word.
fn lowest_bin_at_or_after(mask: u32, start: u32) -> u32 {
    let below = if start >= u32::BITS {
        u32::MAX
    } else {
        (1 << start) - 1
    };
    let bits = mask & !below;
    if bits == 0 {
        NONE
    } else {
        bits.trailing_zeros()
    }
}

/// The class a size falls in, rounded down, so a node is never offered for a class smaller than it is.
fn class_floor(size: u32) -> u32 {
    if size < MANTISSA_VALUE {
        return size;
    }
    let highest = 31 - size.leading_zeros();
    let mantissa_start = highest - MANTISSA_BITS;
    let mantissa = (size >> mantissa_start) & MANTISSA_MASK;
    ((mantissa_start + 1) << MANTISSA_BITS) | mantissa
}

/// The class that fits a size, rounded up, so the request never lands in a class too small for it.
fn class_ceiling(size: u32) -> u32 {
    if size < MANTISSA_VALUE {
        return size;
    }
    let highest = 31 - size.leading_zeros();
    let mantissa_start = highest - MANTISSA_BITS;
    let mut mantissa = (size >> mantissa_start) & MANTISSA_MASK;
    if size & ((1 << mantissa_start) - 1) != 0 {
        mantissa += 1;
    }
    // `+` and not `|`: a mantissa that rounds up carries into the exponent, which is the next octave.
    ((mantissa_start + 1) << MANTISSA_BITS) + mantissa
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn a_request_takes_the_smallest_class_that_fits() {
        let mut allocator = OffsetAllocator::new(4096);
        let left = allocator.allocate(1024).unwrap();
        let _spacer = allocator.allocate(64).unwrap();
        let middle = allocator.allocate(2048).unwrap();
        let _right = allocator.allocate(960).unwrap();
        allocator.free(left);
        allocator.free(middle);

        // 1024 is the boundary itself: the smaller hole holds it, so the larger hole stays untouched.
        assert_eq!(allocator.allocate(1024).unwrap().offset(), 0);
        // One byte more rounds up a whole class, and now only the larger hole can hold it.
        assert_eq!(allocator.allocate(1025).unwrap().offset(), middle.offset());
    }

    #[test]
    fn a_fitting_node_behind_a_too_small_head_is_still_found() {
        // One class spans several sizes, and the head of a request's own class can be one of the
        // smallest. Answering with the head alone therefore refuses a request the range can serve:
        // 97 and 103 share a class, and a request of 100 needs the second one.
        let mut allocator = OffsetAllocator::new(4096);
        let small = allocator.allocate(97).unwrap();
        let _left = allocator.allocate(1024).unwrap();
        let roomy = allocator.allocate(103).unwrap();
        let _rest = allocator.allocate(2872).unwrap();

        // Freed in this order, 103 is filed first and 97 lands on its head, which is too small.
        allocator.free(roomy);
        allocator.free(small);

        let fitted = allocator
            .allocate(100)
            .expect("the 103-byte hole holds 100 bytes");
        assert_eq!(fitted.size(), 100);
    }

    #[test]
    fn a_request_for_the_whole_range_is_served() {
        // A page dedicated to one allocation is exactly as large as its single request, and
        // `33554447` is not a class edge, so a node filed under one class is searched for under the
        // next: nothing finds it and a large buffer is refused on a GPU that has the room.
        for size in [4096u32, 4097, 1 << 20, 33554447] {
            let mut allocator = OffsetAllocator::new(size);
            let allocation = allocator
                .allocate(size)
                .expect("the range holds one request");
            assert_eq!(allocation.offset(), 0);
            assert_eq!(allocation.size(), size);
        }
    }

    #[test]
    fn a_free_merges_with_a_free_neighbour() {
        let mut allocator = OffsetAllocator::new(3072);
        let first = allocator.allocate(1024).unwrap();
        let middle = allocator.allocate(1024).unwrap();
        let last = allocator.allocate(1024).unwrap();

        allocator.free(middle); // Both neighbours are live, so nothing coalesces yet.
        allocator.free(first); // The next node is free: merges forward.
        allocator.free(last); // The previous node is now the merged one: merges backward.

        // Only a node that spans all three can hold this, so one skipped merge refuses the request.
        assert_eq!(allocator.allocate(3072).unwrap().offset(), 0);
    }

    #[test]
    fn a_sequence_that_would_exceed_the_waste_bound_is_compacted() {
        const REQUEST: u32 = 961;
        // One above a class floor, so its class is the largest any request can be rounded up to.
        const COPIES: u32 = 102;
        let range = REQUEST * COPIES;
        let mut allocator = OffsetAllocator::new(range);

        let mut live = 0;
        let mut taken = 0;
        while let Some(allocation) = allocator.allocate(REQUEST) {
            assert_eq!(allocation.offset(), live);
            live += allocation.size();
            taken += 1;
        }

        // Every copy fits: each request's remainder goes back to the free list and the next request
        // lands in it, so the range is packed exactly instead of stranding a class-sized tail.
        assert_eq!(taken, COPIES);
        assert_eq!(allocator.free_bytes(), 0);
    }
}
