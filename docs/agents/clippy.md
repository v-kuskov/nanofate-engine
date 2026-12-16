# Clippy policy

The workspace uses stricter Clippy lints than the defaults. The goal is to keep
the code easier to review and safer to run. The policy has two tiers:

- Mandatory rules are active in the root `Cargo.toml` for every crate. A
  warning fails the gate.
- Desirable rules are listed here. A crate turns them on when it is ready. This
  document does not change the code for them.

The source of this policy is two articles:

- [Your Clippy Config Should Be Stricter](https://emschwartz.me/your-clippy-config-should-be-stricter/)
- [Rust Don't Panic](https://www.namtao.com/rust-dont-panic/)

Clippy groups exist for lints that prevent panics, but the article that motivates
this policy says the groups must not be enabled as a whole. The
`restriction` group has contradicting lints, and `pedantic` and `nursery`
fire on many style choices. The policy picks lints one by one.

## How the workspace sets the lint level

- The workspace lints live in `[workspace.lints] ` in the root `Cargo.toml`.
- Every crate has `[lints] workspace = true`. Cargo rejects a crate manifest
  that both inherits workspace lints and states its own `[lints.clippy]`. The
  way to make one crate stricter is a crate-root attribute:
  `#![warn(clippy::unwrap_used)]` or `#![deny(clippy::unwrap_used)]`.
- `make clippy` runs `cargo clippy --workspace --all-targets -- -D warnings`, so
  a warning fails the gate. Local work runs faster when a lint is `warn`.
- `clippy.toml` has the test exemptions for the panic-family rules. A test
  function and a `#[cfg(test)]` module can use `unwrap`, `expect`, `panic`,
  indexing and `dbg!`. A helper function in `crates/*/tests/` does not get
  the exemption. While a crate enforces one of these rules, that helper needs
  `#[expect(<lint>, reason = "...")]`.
- A suppression is always `#[expect(<lint>, reason = "...")]`. A plain
  `#[allow]` fails `allow_attributes`. A suppression that no longer matches a
  warning fails `unfulfilled_lint_expectations`. Replace it or remove it.

## Mandatory rules

These rules are active in the root `Cargo.toml`. Every crate inherits them and
the current tree passes them.

### Rust lints

| Rule | Prevents |
| --- | --- |
| `unsafe_code = deny` | Unsafe code anywhere the crate does not expect it. |
| `unsafe_op_in_unsafe_fn` | Unsafe work in an unsafe function without a block. |
| `missing_debug_implementations` | Public types that cannot print for diagnosis. |
| `broken_intra_doc_links` | Docs that point at names that do not exist. |

### Clippy lints

| Rule | Prevents |
| --- | --- |
| `undocumented_unsafe_blocks` | An unsafe block with no `SAFETY:` argument. |
| `allow_attributes_without_reason` | A suppression that gives no reason. |
| `allow_attributes` | A plain `#[allow]` instead of `#[expect(..., reason = "...")]`. |
| `dbg_macro` | Debug output in a committed file. |
| `clone_on_ref_ptr` | A clone of a reference-counted value that hides the shared ownership. |
| `todo` | A placeholder panic in code. |
| `unimplemented` | A placeholder panic in code. |
| `get_unwrap` | A panic from a failed lookup after a length check. |
| `unchecked_time_subtraction` | An `Instant` subtraction that panics when the second is later. |
| `let_underscore_future` | A future that is dropped without being awaited. |
| `await_holding_lock` | A lock guard held across an await point. |
| `await_holding_refcell_ref` | A `RefCell` borrow held across an await point. |
| `if_let_mutex` | The old scoped-lock deadlock shape. |
| `large_futures` | A future large enough to overflow a stack. |
| `mem_forget` | A leak where a `Drop` impl must do the work. |
| `unnecessary_safety_doc` | A safety section on a function that has no unsafe contract. |
| `unnecessary_safety_comment` | A `SAFETY:` comment on safe code. |
| `float_cmp_const` | An exact comparison of a float against a constant. |
| `lossy_float_literal` | A float literal that the type rounds. |
| `invalid_upcast_comparisons` | A comparison that an upcast makes always true or false. |
| `rc_mutex` | A mutex inside an `Rc`. |
| `debug_assert_with_mut_call` | A debug assertion whose side effect also changes release behaviour. |
| `iter_not_returning_iterator` | An `iter` method that does not return an iterator. |
| `expl_impl_clone_on_copy` | A manual `Clone` impl that disagrees with `Copy`. |
| `infallible_try_from` | A `TryFrom` impl whose error is `Infallible`. |
| `string_slice` | A string index that panics on a UTF-8 boundary. |
| `cast_possible_wrap` | A cast from a wider unsigned type to a signed type that can wrap. |
| `unused_result_ok` | `.ok()` on a result that throws the error away. |
| `float_cmp` | An exact float comparison where the intent is not stated. |
| `assertions_on_result_states` | An assertion that reports only `is_ok` or `is_err` and hides the error. |

`clippy.toml` also bans `std::process::exit`, `std::mem::forget` and
`std::dbg` as disallowed methods and macros. The reason stays beside the ban.
A call site that is right needs `#[expect(clippy::disallowed_methods, reason = "...")]`.

## Desirable rules

These rules match the security and safety goal, but the current tree does not
pass them. The counts come from a Clippy run with the test exemptions active.
The counts are a snapshot. A crate that starts to enforce a rule comes off this
list for that rule.

### Panics

The lints from the panic family. The current standard in `docs/agents/code.md`
allows a panic for a programmer error that has no meaningful recovery. These
rules make each such panic a decision that carries a reason.

| Rule | Findings | Crates | Why it is not mandatory yet |
| --- | --- | --- | --- |
| `unwrap_used` | 100 | assets-pipeline 72, assets 20, vfs 7, backend 1 | Most sites are tests. One production site in `backend/src/vulkan/instance.rs` is a fixed layer name. |
| `expect_used` | 481 | backend-test 246, assets-pipeline 102, backend 47, cook 40, assets 35, vfs 11 | The message states the invariant, but many call sites hold a checked invariant that cannot return a value instead. |
| `panic` | 70 | assets-pipeline 21, backend-test 20, cook 11, backend 8, assets 5, vfs 4, async 1 | Some are programmer-error panics that the standard allows. A few are in the backend error mapping. |
| `indexing_slicing` | 278 | assets-pipeline 136, assets 49, containers 44, backend 36, backend-test 10, cook 3 | Many are in containers and in code that checks the bound first. Each fix can change the seam. |
| `unreachable` | 3 | assets-pipeline 2, cook 1 | Each site states an invariant in its message. Replacing the macro changes an error seam. |
| `panic_in_result_fn` | 15 | backend 11, assets-pipeline 2, vfs 2 | Many functions return `Result` and a panic for a programmer error. A change makes those paths errors. |
| `unwrap_in_result` | 37 | assets-pipeline 25, backend 8, assets 4 | A function that returns `Result` still unwraps a checked conversion. The conversion must become an error. |
| `arithmetic_side_effects` | 307 | assets-pipeline 147, assets 48, backend 43, backend-test 37, containers 20, cook 7, async 5 | The article reports that most findings are noise. A full enable needs checked math or a stated range. |

### Swallowed errors

| Rule | Findings | Crates | Why it is not mandatory yet |
| --- | --- | --- | --- |
| `let_underscore_must_use` | 46 | async 11, backend 10, vfs 9, backend-test 7, assets-pipeline 4, cook 4, assets 1 | Most sites deliberately ignore a lock result or a join result. Each one needs a stated reason. |
| `map_err_ignore` | 13 | assets-pipeline 8, assets 2, backend 2, vfs 1 | The error maps to a type that carries no source. That is a seam decision. |

### Unsafe code

| Rule | Findings | Crates | Why it is not mandatory yet |
| --- | --- | --- | --- |
| `multiple_unsafe_ops_per_block` | 10 | backend 8, containers 2 | Each block must split into one operation per block, which changes the code shape. |

### Numeric casts

| Rule | Findings | Crates | Why it is not mandatory yet |
| --- | --- | --- | --- |
| `cast_sign_loss` | 11 | assets-pipeline 7, backend 3, vfs 1 | A sign loss needs a checked conversion or a stated range. |
| `cast_possible_truncation` | 135 | assets-pipeline 52, assets 30, backend 23, containers 15, backend-test 12, cook 2, vfs 1 | Each cast needs a stated range or a checked conversion. |
| `cast_precision_loss` | 41 | assets-pipeline 32, backend 5, backend-test 4 | The counts cover large integer or float conversions in the content pipeline. |
| `as_conversions` | 404 | assets-pipeline 185, assets 79, backend 66, backend-test 32, containers 32, vfs 7, cook 3 | The source article from namtao recommends a ban on every `as` cast. This overlaps the three cast rules and is the widest change. |

### Lint groups and exit

- `clippy::exit` duplicates the `std::process::exit` ban in `clippy.toml`.
  The current tree calls it at 2 justified sites in `backend-test`, which hold
  an `#[expect]` already. Do not add the lint.
- `pedantic` and `nursery` are not single rules. A full enable fires 1222
  times today, mainly on `missing_const_for_fn` and style. The source articles
  warn against a whole-group enable. Treat a group as a per-crate question, not
  as a rule to turn on for the workspace.

## Rollout

1. A new crate starts with the mandatory baseline and no strict rule of its own.
   Make the feature work first.
2. When the user starts to harden a crate, pick one desirable rule at a time.
   Put `#![warn(clippy::<rule>)]` at the crate root, fix the sites, then move
   the rule into `#![deny(clippy::<rule>)]`. A warning in a crate-root attribute
   still fails `make clippy` because the gate adds `-D warnings`.
3. A site that is right by an invariant keeps the code and gets
   `#[expect(clippy::<rule>, reason = "...")]`. The reason states the
   invariant. The rule then stays on for the crate.
4. When every crate enforces a rule, move it from the crate root to the root
   `Cargo.toml` `[workspace.lints.clippy]` and remove it from the crate roots.
   Then mark the rule mandatory in this document and remove it from the
   desirable list.

### Panic rule and the coding standard

The panic-family rules and `docs/agents/code.md` agree only when each panic
states why recovery is not meaningful. Before a crate enforces `unwrap_used`,
`expect_used` or `panic`, look at every site against that rule. A site that
panics on external data is a bug and becomes an error. A site that panics on a
broken invariant of its own type stays a panic and gets a reason.
