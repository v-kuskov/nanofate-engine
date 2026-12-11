# The drain of one Bundle

This model states the design that shipped, and five rules that a correct cook
holds. Each rule is one concern, so a failure names the concern. The code is
`crates/assets-pipeline/src/requests.rs` and `BundleCook::parts` in
`crates/assets-pipeline/src/cook/build.rs`.

The design is the one rule of the request set: `record` claims the Asset Id
before it inserts the request, so a second request of that id enters no set, and
a part claims its id as well. The model states that design alone. It holds no
switch, and no config models an older design.

## The states

The model holds the request set of one Bundle, with four Asset Ids. Asset 1 is
the Root Asset, and it asks for assets 2 and 4. Asset 2 asks for asset 3, and
asset 3 asks for asset 2. Asset 4 asks for nothing.

| Variable | The code | The model |
| --- | --- | --- |
| `pending` | `pending: BTreeMap<AssetId, Member>` | the set of the Asset Ids that wait for a Task |
| `claimed` | `claimed: BTreeSet<AssetId>` | the Asset Ids that a part answers or that a Task packs |
| `parts` | `parts: BTreeMap<AssetId, Part>` | the count of the parts of each Asset Id |
| `inFlight` | `in_flight: BTreeSet<AssetId>` | the count of the Tasks that pack each Asset Id |
| `bakes` | none | the count of the Tasks that the drain started for each Asset Id |
| `refs` | the refs of a `Part` | the Asset Ids that the parts of each id reference |
| `requested` | none | every Asset Id that a Root Asset or a Task asked for |

`Workers` bounds the Tasks that pack a request at one time, as the thread pool
of the Executor does.

The chart draws these states: "The Roots pack", "The drain waits for a request",
"Tasks pack the requests", and "Every id holds its part". The view also names
"Asset N holds two parts" and "Assets N and M hold two parts"; no config of this
model reaches them, and a mutant reaches them only by breaking a rule.

## The rules

- `EveryNeededAssetIsPacked`: when the drain stops, every Asset Id that a Root
  Asset or a Task asked for has a part.
- `OnePartPerId`: no Asset Id ever has two parts.
- `OneBakePerId`: the drain starts one Task per Asset Id at most once, for the
  whole cook.
- `EveryReferenceResolves`: when the drain stops, every Asset Id that a part
  references has a part of the same Bundle.
- `DeterministicParts`: the parts equal the closure of the Roots, so they follow
  from the config and not from the order in which the Tasks ran. This is the
  form that `BundleCook` uses for `TheBundleIsTheClosure`.

`OnePartPerId` and `OneBakePerId` stay apart. Two Tasks can pack one id and only
one part survive, which holds one part per id while the cook packs the same
bytes twice, and a BC7 texture costs a minute. `OneBakePerId` counts the bakes,
so it fails one step before `OnePartPerId` fails.

`TypeOK` states the types of the variables and `InFlightCount <= Workers`.

## The configs

Each config runs with `SPECIFICATION Spec` and `INVARIANT TypeOK
EveryNeededAssetIsPacked OnePartPerId OneBakePerId EveryReferenceResolves
DeterministicParts`.

| Config | Workers | States | Steps | Result |
| --- | --- | --- | --- | --- |
| `DrainOneWorker.cfg` | 1 | 23 | 31 | every rule holds |
| `Drain.cfg` | 2 | 37 | 80 | every rule holds |
| `DrainThreeWorkers.cfg` | 3 | 39 | 92 | every rule holds |

One Worker is enough for the drain to end, because the drain waits for a request
without a blocking call. On one Worker the drain parks while the one Task packs,
and it takes the request that the Task recorded.

## Non-vacuity

A rule that always holds proves little, so each rule was refuted by a throwaway
copy of the model outside the repo. Each copy breaks one rule. The copies are
deleted. Each ran with `Workers = 3`.

| Mutant | The break | Rules it refuted, with the shortest path |
| --- | --- | --- |
| `no-claim` | `Admits(S) == S`: `record` stops claiming | `OneBakePerId` 6, `OnePartPerId` 8, `DeterministicParts` 12 |
| `early-end` | `TheDrainEnds` drops `pending = {}` | `EveryNeededAssetIsPacked` 2, `EveryReferenceResolves` 2, `DeterministicParts` 2 |
| `lost-request` | the ask records the reference but admits no request | `EveryNeededAssetIsPacked` 7, `EveryReferenceResolves` 7, `DeterministicParts` 7 |
| `silent-task` | `ATaskSettles` drops `Deps[i] \subseteq requested` | `DeterministicParts` 6, and no other rule |
| `no-refs` | the ask records no reference (control) | nothing; 26 states, 58 steps |

The `no-claim` mutant needs a search bound, `CONSTRAINT BakeBound`, which stops
the search at the second bake of one id. The shipped `take` has no guard, so
without the bound the mutant lets one id leave the set again and again, and TLC
never ends.

What the table shows:

- `OnePartPerId` is the hardest to refute. Only one mutant breaks it, that mutant
  deletes the claim, which is the whole design, and the break needs 8 steps
  because two Tasks must pack one id and both must settle.
- `OneBakePerId` breaks at step 6 of the same mutant, on the second `take`,
  before any part exists. That is the reason it is a rule of its own.
- `EveryReferenceResolves` cannot be refuted alone. Every reference is also a
  request, so a break of it always breaks `EveryNeededAssetIsPacked` as well.
  The two are not the same rule in the code, where a processor records a request
  and the payload carries a ref, but this model writes both in one step.
- `DeterministicParts` is the only rule a mutant refutes by itself, with
  `silent-task`: a Task that returns its part before it records its requests.
- The `no-refs` control refutes nothing, which shows that
  `EveryReferenceResolves` is only as strong as the references that the model
  records.

## What the model leaves out

- The termination and the fairness of the Executor. The model states no liveness
  rule and no fairness condition. It lets each Task settle or ask at any time, so
  a schedule that never settles a Task reaches no end state, and the model says
  nothing about it. The end of a Bundle is the rule of the request set:
  `Requests::next` returns `None` when no request pends and no Task packs one.
  That rule is `TheDrainEnds`. That the Executor runs every Task at some time is
  an assumption of the Executor, not a rule of the request set.
- The failure and the panic paths. `settle` keeps the first reason and the first
  panic payload, `poll_next` reports one of them after the Tasks that still pack
  a request settle, and a Task that panics still ends its flight. Every Task here
  settles a part, so no config reaches a failure.
- The bytes of a reference. A reference is one Asset Id here. The code writes an
  index into the payload table, so a wrong index names a part that the Bundle
  holds but that the part does not mean. `EveryReferenceResolves` checks that the
  id resolves, not that the payload of that id is the one the part needs.
- The name that a part carries. A part is one unit here. The rule that one name
  reaches one part is the rule of
  `docs/tla/assets-pipeline/bundle-layout/BundleLayout`.
- The order of the requests. The code takes the lowest pending id first, which
  decides the order of the entries of the file and no rule of this model. The
  model takes any pending id, so it explores more schedules than the code runs.
- The other Bundles of one cook. Each Bundle holds its own request set, so the
  work of one Bundle is the work of this model.

## How to run it

Run from the repo root, on native Windows. `--out` must be a fresh directory
outside the repo.

    node --disable-warning=ExperimentalWarning C:/Users/nene/.agents/skills/statechart/scripts/statechart.ts docs/tla/assets-pipeline/drain/Drain.tla --config docs/tla/assets-pipeline/drain/Drain.cfg --view docs/tla/assets-pipeline/drain/Drain.view.mjs --out <FRESH DIR>

Use `--config DrainOneWorker.cfg` or `--config DrainThreeWorkers.cfg` for the
other Worker counts. Exit code 0 means every rule holds. Exit code 1 means a rule
broke, and `report.md` in the output directory gives the shortest path.
