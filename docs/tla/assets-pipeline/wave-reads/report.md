# One cook, keyed by the files each Member read

This model states the Read Set and the Source Hash, and three rules that a cook
holds over them. Each rule is one concern, so a failure names the concern.

A Member is packed again when a file that its import read changed. The Read Set is
the set of files that the import opened, and the Bundle Record stores the Source
Hash of each of them. A file that two Members read is hashed once, because one
cache serves the whole cook.

This proof starts where `docs/tla/assets-pipeline/wave-cook` ends, with the Members
of one Bundle in hand. That a wave settles before the next one starts is
`NoTaskOutlivesTheScope` in `docs/tla/async/scope`.

## The states

The model holds two Members and three files. Member `m1` reads `a` and `b`, so
it is a source with an include. Member `m2` reads `a` alone, so the two Members
share one file. File `c` is read by no Member, which is the file whose change must
cost nothing.

| Variable | The code | The model |
| --- | --- | --- |
| `phase` | the cook of one Bundle | idle, cooking or cooked |
| `version` | the bytes of a file | the version of each file |
| `row` | the `member_source` rows | the version that each row names |
| `old` | none | the row as it stood when the cook started |
| `how` | `Baked::{Packed, Current}` per Member | packed or kept, or none yet |
| `cached` | `Hashes` | the files already hashed in this cook |
| `hashes` | one hash per file per cook | the count of the hashes of each file |

The rules read `old` and not `row`. `row` is what the cook writes as it goes, so
a rule stated over the live row would hold after every pack and say nothing.

## The rules

- `NoStaleMember`: a Member that was kept holds the bytes of every file it read,
  as the file is now.
- `UnreadFileRepacksNothing`: a cook packs no Member whose files all still match
  its row, so a file that no Member read costs no work.
- `HashedOnce`: a file that two Members read is hashed once per cook.

## Non-vacuity

A rule that always holds proves little, so each rule was refuted by a copy of
`ReadCook.tla` with one thing broken. Each copy was run once and then deleted. The
copies were throwaway, and this directory does not keep them.

| The copy broke | The rule it refuted, with the shortest path |
| --- | --- |
| `pack-current`: `Pack` loses its `~Current(m)` guard, so a Member that is current is packed again | `UnreadFileRepacksNothing` in 4: start a cook, a Member packs, a Member packs, the cook finishes |
| `no-cache`: `HashReads` hashes a file for every Member that reads it, so `cached` no longer stops the second hash | `HashedOnce` in 3: start a cook, a Member is kept, a Member is kept |
| `keep-any`: `Keep` stops comparing the row to the file | `NoStaleMember` in 5: edit a file, start a cook, a Member is kept, a Member packs, the cook finishes |

`UnreadFileRepacksNothing` is the rule that a wasteful cook breaks and a stale cook
does not: a Member that is current costs a full BC7 encode if the keep decision
does not come first. That is why the model states the keep decision as a guard on
`Pack` and not only as a guard on `Keep`.

## What the model leaves out

- The wave loop. `wave-cook` proves that the loop settles every queued Asset Id;
  this proof starts where that one ends.
- The bytes. `version` is a version, not a hash, so a colliding hash is outside it.
- The Bundle Record's trust rule and dirty mark. The model takes the record as
  trusted, because `debug-cook` states those rules.
- A Member that fails. Every Member settles here, so no rule needs an exemption.

## How to run it

Run from the repo root, on native Windows. `--out` must be a directory that does not
exist yet.

    node --disable-warning=ExperimentalWarning C:/Users/nene/.agents/skills/statechart/scripts/statechart.ts docs/tla/assets-pipeline/wave-reads/ReadCook.tla --config docs/tla/assets-pipeline/wave-reads/ReadCook.cfg --view docs/tla/assets-pipeline/wave-reads/ReadCook.view.mjs --out <FRESH DIR>

TLC reaches 48 states and 80 steps, and every rule holds.
