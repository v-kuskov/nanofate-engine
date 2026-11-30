# Containers

Generational-handle container library. Pools that mint and reclaim handles over slots, and side maps keyed by caller-owned handles.

## Language

**Handle**:
A 32-bit generational name of one value in a Pool, minted by the Pool. It cannot dangle: once its value is removed, the name resolves to nothing.
_Avoid_: id, reference, pointer, generational index

**Pool**:
The authority that owns its values: it mints and reclaims Handles and decides which Handles still name a live value.
_Avoid_: arena, store, allocator, registry

**Map**:
A side table of values under caller-owned Handles: it never mints, reclaims, or validates a Handle.
_Avoid_: dictionary, hash map, key-value store

**Dense**:
A layout where values pack into one contiguous slice; a removal moves the last entry into the gap.
_Avoid_: packed, compact

**Sparse**:
A layout where every value keeps its position; a removal leaves an empty place behind.
_Avoid_: scattered, stable
