# Descriptors use only Set 0 and Set 1

A Pipeline Layout merges up to four sets from its shaders, and any later set takes push descriptors. The backend binds only two for every pipeline: Set 0 is the Resource Table, Set 1 carries Descriptors. A set-index parameter was the alternative; we rejected it to keep the binding interface minimal.

## Consequences

- A shader that declares Set 2 or Set 3 is out of reach of the backend API until this decision changes.
- The Gpu owns the one Resource Table and binds it itself; callers never pass a descriptor set at Set 0.
