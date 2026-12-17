# The proofs of the cooking process

The cook must hold four conditions: no crashes, every changed asset built on success
in a Debug cook, every reference valid at all times, and no unreferenced asset in the
Bundle on success. This file maps each condition to the model that proves it and the
rule that states it. Each rule is one concern, so a failure names the concern.

The Executor model and the three wave models describe the code as it is.
`docs/tla/assets-pipeline/drain/` went with the request set that it proved. The
models that the directory still holds survive unchanged, because the record sees a
Member and not a wave, and the wave loop walks the closure of the roots.

## Where the models live

| Context | Directory | Module |
| --- | --- | --- |
| Async | `docs/tla/async/executor/` | `Executor.tla` |
| Assets Pipeline | `docs/tla/assets-pipeline/wave-cook/` | `WaveCook.tla` |
| Assets Pipeline | `docs/tla/assets-pipeline/wave-reads/` | `ReadCook.tla` |
| Assets Pipeline | `docs/tla/assets-pipeline/wave-panic/` | `PanicCook.tla` |

Each directory holds the module, every `.cfg` file that the module runs under, the
`.view.mjs` that draws the chart and a `report.md`. The report states the rules, the
states, what the model leaves out, and the copies that refuted the refutable rules.
Each copy broke one thing, was run once, and was then deleted. The copies were
throwaway and no directory keeps them.

## Condition to proof

| Condition | Model | Rules |
| --- | --- | --- |
| no crashes | `wave-cook` | `OneBakePerId`, `OnePartPerId`, `EveryQueuedIdSettles` |
| no crashes, when a Task panics | `wave-panic` | `APanicWritesNothing`, `APanicIsNamed`, `NoPartialFile` |
| every changed asset is built on success in a Debug cook | `wave-cook`, `wave-reads` | `NoStaleFile`, `NoStaleMember`, `UnreadFileRepacksNothing`, `HashedOnce` |
| every reference stays valid | `wave-cook` | `EveryReferenceIsKnown` (every step), `EveryReferenceResolves` (the end) |
| no unreferenced asset in the Bundle on success | `wave-cook` | `NoOrphan` |
| a wave settles before the next one starts | `wave-cook` | the cook runs one wave in one `rayon::scope`, which returns only after every task of the wave has finished |
| Shutdown settles every Task, joins the Workers and respects the Worker bound | `executor` | `EveryTaskSettlesAtJoin`, `QueuedTasksDropAtShutdown`, `NoTaskRunsAfterJoin`, `WorkerBoundIsRespected` |

The last row is the Async context's rule and not the cook's. A wave is a
`rayon::scope` on the global pool: the cook spawns one task per Member into it, and
the `rayon::scope` returns only once the wave has settled. The wave models take that
wait as given, because it is the `rayon` guarantee and no model states it. A queued
Task may still start while the Executor stops, and Join waits for it; `executor`
records `NoQueuedTaskStartsAfterStop` as dropped, and `BorrowDropsBeforeGuard`
went with the Scope.

## Where the wave models stop, and which model continues

| Outside the wave models | Model |
| --- | --- |
| the Bundle Record: dirty mark, trust rule, commit | `assets-pipeline/debug-cook`: `NoStaleFile`, `FileAndRowAgree`, `NoOrphan`, `RecordNotTrustedRebuilds` |
| the Release cook: a failed Member fails the Bundle | `assets-pipeline/bundle-cook`: `AFailedBuildWritesNothing`, `AFailedBuildKeepsTheOldBundle` |
| the Read Set and the Source Hash | `wave-reads` |
| the layout and the Name Index | `assets-pipeline/bundle-layout`: `OneMemberPerName`, `EveryPartIsAnEntry`, `TheWriterCannotFail`, `NoPartIsLost` |
| the closure of the roots and the references | `assets-pipeline/bundle-cook`: `TheBundleIsTheClosure`, `NoDanglingRef`, `EveryRequestIsPacked`, `TheMapBoundsTheWork` |
| a panicking Task | `wave-panic` |

## The rule that holds by construction

`OnePartPerId` has no copy that refutes it, and `wave-cook`'s report names it as the
rule that holds by construction. The wave is a map keyed by Asset Id, and a part is
written once under that key. No set records which Asset Id is in flight, because the map
already answers that question.

`OneBakePerId` and `EveryReferenceIsKnown` still need a rule, and one change breaks
both: the loop forgetting what it queued. `wave-cook`'s report records both paths.

## The other proofs in the tree

`docs/tla/containers/`, `docs/tla/vfs/` and `docs/tla/backend/` hold proofs of their own crates, and
`docs/tla/assets-pipeline/` also holds `meshlet-build` and `transform-algebra`. This
map covers the cooking process only.

## Running everything

Run each model from the repo root, on native Windows. `--out` must be a directory that
does not exist yet.

    node --disable-warning=ExperimentalWarning C:/Users/nene/.agents/skills/statechart/scripts/statechart.ts <MODULE>.tla --config <CFG> --view <MODULE>.view.mjs --out <FRESH DIR>

Exit code 0 means every rule holds. Exit code 1 means a rule broke, and `report.md` in
the output directory gives the shortest path.

| Module | Config | States | Steps |
| --- | --- | --- | --- |
| `Executor` | `Executor.cfg` | 48 | 79 |
| `WaveCook` | `WaveCook.cfg` | 184 | 317 |
| `WaveCook` | `WaveCookMutual.cfg` | 968 | above the chart budget, so no chart |
| `ReadCook` | `ReadCook.cfg` | 48 | 80 |
| `PanicCook` | `PanicCook.cfg` | 14 | 21 |
