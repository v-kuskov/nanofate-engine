# One Debug cook of one Bundle, in waves

This model states the wave loop of a Debug cook, as `crates/assets-pipeline/src/cook/build.rs`
runs it, and seven rules that a wave cook holds. Each rule is one concern, so a
failure names the concern.

The loop is one fact: **a wave is a map keyed by Asset Id**. A cook takes the Root
Assets as its first wave, every Task of a wave packs one Member, and what the Member
asked for becomes the next wave. The cook ends when a wave settles and asks for
nothing. No set records which Asset Id is in flight, because the map already answers
that question: an Asset Id enters one wave at most, and the loop starts one Task per
Asset Id.

The loop opens one Scope per wave and returns from it before the next wave starts, so
the wave settles before the next one starts. That is `NoTaskOutlivesTheScope` in
`docs/tla/async/scope`, and this model takes it by name.

## The states

The model holds one Bundle with two Asset Ids. Asset 1 asks for 2, and 2 asks for
itself, so a wave can ask for an Asset Id that the loop already holds. A second
config runs three Asset Ids where 2 and 3 ask for each other, so a mutual reference is
one of the paths.

| Variable | The code | The model |
| --- | --- | --- |
| `phase` | the cook of one Bundle | idle, cooking or cooked |
| `roots` | the Root Assets of the Bundle Config | the Asset Ids of the first wave |
| `wave` | the wave being cooked | the Asset Ids that wait for a Task |
| `next` | the next wave under construction | the Asset Ids that settled Members asked for |
| `known` | `known`: every Asset Id the loop queued | every Asset Id ever queued |
| `bakes` | one Task per Asset Id | the count of Tasks the loop started for each Id |
| `parts` | `data: BTreeMap<AssetId, CookedAssetData>` | the count of the parts of each Id |
| `kept` | `current: BTreeSet<AssetId>` | the Ids that hold the file an earlier cook wrote |
| `failed` | `failed: BTreeSet<AssetId>` | the Ids whose Task failed |
| `refs` | the refs of a `CookedAssetData` | the Asset Ids that each settled Member references |
| `files` | the Debug Bundle directory | the files that the directory holds |
| `src` | the bytes of a source file | the version of each source file |
| `row` | the `member` and `member_source` rows | the source version that each row names, or none |
| `waves` | none | the number of the wave being cooked |

The chart draws these states: "Ready", "Cooking [wave 1]", "Cooking [wave 1 settled]",
"Cooking [wave 1, the last]", "Cooking [wave 2]", "Cooking [wave 2, the last]",
"Cooked" and "Cooked [a member kept its old file]".

## The rules

- `OneBakePerId`: the loop starts one Task per Asset Id, for the whole cook.
- `OnePartPerId`: no Asset Id ever holds two parts.
- `EveryQueuedIdSettles`: every Asset Id the loop queued is packed or kept when the
  cook ends, so no Task waits for a wave that never comes.
- `NoStaleFile`: every Member that did not fail holds the bytes of its source as the
  source is now.
- `EveryReferenceIsKnown`: every Asset Id a part references was queued when the part
  was made, so the loop settles it.
- `EveryReferenceResolves`: every reference names an asset of the same Bundle when the
  cook ends.
- `NoOrphan`: no file of the Debug Bundle is left for an Asset Id that no Root Asset
  reaches.

The first three are the three ways a cook can crash: two Tasks bake one Asset Id, two
parts answer one Asset Id, or a Task waits for a wave that never comes. `OnePartPerId`
holds by construction, because the wave is a map keyed by Asset Id and a part is
written once under that key. The other two are rules the loop can still break, and the
copies below break them.

`EveryReferenceIsKnown` and `EveryReferenceResolves` are two rules and not one. The
first holds at every step of the cook, so a reference is never dangling while the
Bundle is being built. The second holds only when the cook ends, because a Member may
reference an Asset Id that a later wave packs. Together they say that a reader of the
finished Bundle finds every asset that a part names.

## The configs

| Config | Asset Ids | States | Steps | Chart | Result |
| --- | --- | --- | --- | --- | --- |
| `WaveCook.cfg` | 2 | 184 | 317 | 8 states, 9 arrows | every rule holds |
| `WaveCookMutual.cfg` | 3 | 968 | — | above the chart budget | every rule holds |

`WaveCook.cfg` draws the chart. `WaveCookMutual.cfg` adds the mutual reference that
`Asks` cannot express with two Asset Ids, and its state count passes the 500-state
chart budget, so it checks the rules and draws no chart.

## Non-vacuity

A rule that always holds proves little, so each refutable rule was refuted by a copy of
`WaveCook.tla` with one thing broken. Each copy was run once and then deleted. The
copies were throwaway, and this directory does not keep them.

| The copy broke | The rule it refuted, with the shortest path |
| --- | --- |
| `forget-queued`: the settle actions stop recording what they queued, so `known' = known` | `EveryReferenceIsKnown` in 2 steps: start a cook, a Member settles. `OneBakePerId` in 6: start, settle, next wave, settle, next wave, settle |
| `no-sweep`: `Sweep` leaves the directory as it found it, so `files' = files` | `NoOrphan` in 4: a Root Asset leaves the config, start a cook, a Member settles, the cook sweeps |
| `release-rule-in-debug`: `Fail` stops keeping the file, so a Debug cook applies the Release rule | `EveryQueuedIdSettles` in 4: a Root Asset leaves the config, start, settle, sweep. `EveryReferenceResolves` in 5: a Root Asset leaves the config, start, settle, settle, sweep |
| `no-version-check`: `Keep` stops comparing the source to the row | `NoStaleFile` in 5: edit a source, a Root Asset leaves the config, start, settle, sweep |

`OnePartPerId` has no copy, because no copy of this model can break it. The wave is a
map keyed by Asset Id, and a part is written once under that key. That is why no set
records which Asset Id is in flight.

What the table shows:

- `EveryReferenceIsKnown` is the first rule to break when the loop forgets what it
  queued: a Member references an Asset Id that no wave will ever hold, at the first
  settle. That is why the loop records the request when it is made and not when the
  Task starts.
- `OneBakePerId` needs six steps and two waves to break, because the Asset Id must
  leave `known` and re-enter a wave before it bakes twice.
- `NoOrphan` needs a Root Asset to leave the config and a cook to run after it. The
  model starts with a file for every Asset Id, which is the Debug Bundle that the last
  cook left, so the first cook that reaches fewer Asset Ids is the one that must sweep.
- `release-rule-in-debug` refutes two rules with one change, which is what the Release
  rule buys: a Member that fails and is not kept is a Member the loop queued and never
  settled, and it is an Asset Id that a part may still reference.

## What the model leaves out

- The Release cook. A Member that fails keeps its file here, which is the Debug rule. A
  Release cook fails the whole Bundle instead, and `BundleCook` states that rule.
- The Bundle Record's dirty mark, its trust rule and its commit. The model takes the
  record as trusted, because `debug-cook` states those rules. The one fact the model
  takes from the record is the source version of a row.
- The Read Set and the Source Hash. `row` is the version a Member's file was written
  from, and `src` is the version the source holds now. A file that two Members read,
  and a Member that a file that no Member names changed, are both outside it.
- The layout, the Name Index and the two forms of the Output Tree. `files` is the Debug
  Bundle directory as one set, so the model says nothing about a name.
- The Scope that holds one wave. That a wave settles every Task before the next wave
  starts is `NoTaskOutlivesTheScope` in `docs/tla/async/scope`, and the model takes it
  as given.
- The second cook. The model starts from a record that an earlier cook wrote, which is
  the state that a second cook reads, so one cook shows every rule.
- A panicking Task. `Pack`, `Keep` and `Fail` are the three ways a Task settles, and a
  Task that panics is a defect of that Task and not a state of the loop.

## The rest of the cooking process

This model states the loop alone. Three more proofs complete the process:
`wave-reads` states the Read Set and the Source Hash, `wave-panic` states a Task that
panics, and `debug-cook`, `bundle-cook` and `bundle-layout` in this directory state
the Bundle Record, the Release failure, the closure of the roots and the name table.
`docs/tla/README.md` maps every condition to its proof.

## How to run it

Run from the repo root, on native Windows. `--out` must be a directory that does not
exist yet.

    node --disable-warning=ExperimentalWarning C:/Users/nene/.agents/skills/statechart/scripts/statechart.ts docs/tla/assets-pipeline/wave-cook/WaveCook.tla --config docs/tla/assets-pipeline/wave-cook/WaveCook.cfg --view docs/tla/assets-pipeline/wave-cook/WaveCook.view.mjs --out <FRESH DIR>

Use `--config docs/tla/assets-pipeline/wave-cook/WaveCookMutual.cfg` for the mutual
reference. Exit code 0 means every rule holds. Exit code 1 means a rule broke, and
`report.md` in the output directory gives the shortest path.
