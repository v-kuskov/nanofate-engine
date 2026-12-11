# One Debug cook of one Bundle

This model states the design of issue #3, the Debug cook, and four rules that a
Debug cook holds. Each rule is one concern, so a failure names the concern. The
code does not exist yet: tickets #4 to #13 build it. The model is written to be
checked before the code, and it is the reason the Bundle Record carries a dirty
mark.

## The states

The model holds one Bundle with one Member, one source file with two versions,
and at most two cooks. A Member of a Debug Bundle carries no version of its own,
so the record is the only thing that says which bytes a file holds.

| Variable | The code | The model |
| --- | --- | --- |
| `src` | the bytes of a source file | the version of the one source file |
| `bin` | a Debug Mode Asset | the source version that its file was written from, or none |
| `row` | the `member` and `member_source` rows | the source version that its row names, or none |
| `planned` | the plan of the cook | the Members that the plan requests |
| `how` | the report events of a Member | none, kept, packed or failed |
| `phase` | the cook of one Bundle | idle, cooking, committed or done |
| `record` | `meta` and the rows on disk | trusted, dirty or untrusted |
| `trust` | what the cook read when it opened the record | whether the record was trusted at that moment |
| `rounds` | none | how many cooks the model has run |

The chart draws these states: "Ready", "Ready [no usable record]", "Ready [the
last cook did not finish]", "Cooking", "Committed" and "Done". A cook that dies
in "Cooking" leaves "Ready [the last cook did not finish]", which is the state
that the dirty mark exists for.

## The rules

- `NoStaleFile`: every Member that did not fail holds bytes of the source as it
  is now. A failed Member keeps the bytes and the row that it already had, so
  the rule names the failure and nothing else.
- `FileAndRowAgree`: a Debug Mode Asset exists exactly when its row does. A
  crash between the transaction and the sweep leaves the two apart until the
  next cook, which is why the rule is stated over the end of a cook.
- `NoOrphan`: no file is left for a Member that the plan dropped.
- `RecordNotTrustedRebuilds`: a record that does not trust itself keeps nothing.
  A missing record, a corrupt record, a record of another Cook Mode, a record of
  another processor version and a record that a dead cook left dirty all take
  this one path.

## The mark that NoStaleFile needs

A cook writes the Debug Mode Assets first and commits the rows last. A cook that
dies between the two leaves a file that is newer than its row, and the next cook
compares the row to the source. A source that changes and changes back then
passes the test while the file holds the bytes of the version in between.

The model shows the path in nine steps: edit a source, start a cook, a Member
packs and its file lands, the cook dies, edit the source back, start a cook, the
Member looks current and is kept, the record commits, the sweep runs. The file
is stale and nothing failed.

The design answers with the dirty mark. A cook writes `meta` with `dirty` set
before it writes the first file, in its own transaction, and the transaction at
the end clears the mark. A record that says a cook did not finish trusts nothing,
so every Member of the bundle packs again. The price is one full cook after a
crash, which is the price a missing or corrupt record already costs.

The mutant that refutes the rule is a copy of `DebugCook.tla` with one conjunct
removed from `Start`: `record' = record` in place of `record' = "dirty"`. That
copy breaks `NoStaleFile` on the path above. It is a throwaway, as the mutants of
the other models are, and it is not part of this directory.

## What the model leaves out

- The Release cook. The code guards the keep decision with the Cook Mode, and
  the model states a Debug cook alone, so "a Release cook keeps nothing" is one
  branch of the code and not a rule of this model.
- The two forms of the Output Tree. No cook action clears a form, and only a
  config that left the project clears both. A rule over history would need a
  variable that no other rule uses.
- Two Members that were packed from one source, one of which fails. That is what
  a row per Member buys, and it needs more state than the chart budget allows.
- The Name Index and the rename rule, which are one branch of the writer.
- The processor version, which the model folds into "the record trusts itself".
- The clock, the process and the file system. `Crash` is any point before the
  sweep, and it is not a test.

## How to run it

```sh
node --disable-warning=ExperimentalWarning <statechart>/scripts/statechart.ts \
  DebugCook.tla --config DebugCook.cfg --view DebugCook.view.mjs --out <new-dir>
```

TLC reaches 247 states and 704 steps, and every rule holds.
