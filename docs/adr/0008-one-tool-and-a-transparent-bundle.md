# The Cooker is one tool, and a Bundle is transparent to the name that reaches it

The project had a cook library and a separate program, `bundle-inspect`. The author could not cook a project, ask what a Bundle holds, check that a Bundle is sound, or react to a changed source except by writing a test, and the inspector took operating-system paths, refused a directory, decoded no payload and validated nothing. We now ship one program, `cook`, with one vocabulary and one view of the project, and we made a Bundle transparent to the name that reaches it. This record keeps the reasons, because each of the five decisions below looks like a mistake to a reader who did not watch it happen.

## One tool, four jobs

- The tool cooks the Bundles of a project, prints what one holds, reports the Bundle Defects of one, and watches the project for a change. The `bundle-inspect` crate is deleted. Its flat member table and its guarantee that a table read never decodes a payload moved into `inspect --flat`, together with the test that proves the guarantee on a corrupt payload.
- One program, because the cook and the inspection must not disagree about the format. Two programs that read one format are two readers, and every change to the format must reach both.
- The tool is a library with a thin binary. The library holds every job of the command line: `inspect` answers a Document and `validate::run` answers an Outcome, so a later editor or a later game calls the same jobs without a command line. The binary holds the arguments, the exit code and the stream of each form alone. Every cook and every soundness check lives in `assets-pipeline`, and every read of a Bundle lives in `assets`.
- The watcher reaches the disk through the VFS, which gained a watch that reports the virtual path of every change below a directory. The watch drops every change below a directory that the caller names as its own, so the watcher ignores the Output Tree that the tool writes. A crate under `crates/*/src` may not touch the file system itself, and the VFS owns the disk, so the operating system is watched where the disk already lives.

## The sweep keeps the whole plan; the build takes a Cook Selection

- The collect phase walks every Bundle Config of the project and builds the whole plan, whatever the cook is asked for. The sweep removes every file of the Output Tree that no planned Bundle names. Only the build phase takes the Cook Selection.
- A cook that names one Bundle therefore writes that Bundle and leaves every other Bundle as it is.

## Validation needs no record in a Release Bundle

- Three of the four soundness checks derive from the Bundle alone: it opens, every Asset Ref resolves to a Member of the Bundle and names the Asset Type Id of that Member, and a Root Asset reaches every Member. The fourth check needs the Bundle Config and no record: every Root Asset that the config declares must lie at the Asset Id that the config now implies, and that id follows from the source path and the canonical Processor Settings.
- Only freshness needs the Bundle Record, and only a Debug cook writes one. A validation of a Release Bundle therefore reports that it checked no source. It does not fail, because a Bundle that keeps no record is not a defective Bundle.
- Freshness is a line of its own and never a Bundle Defect, so a Bundle whose sources changed is sound. A validation reports every defect of a Bundle and every Bundle that the run names before it exits, so one run gives the full list.

## The machine-readable form is a flag

- Every command prints a human table by default and takes `--json` on request. The exit codes hold in both forms: `0` for success, `1` for a Bundle Defect or a failed cook, and `2` for a usage error or a tool failure. A script branches on the code and never on the text.
- Data goes to the standard output and progress goes to the standard error. Asset Ids print in full 32 hex characters, and no color reaches a standard output that is not a terminal.
- A cook, an inspection and a validation write one document, and a watch writes one object per line, because a watch is a stream and not one answer.

## A Bundle is transparent to the name that reaches it

- The spec asked for an explicit form: a `BundleForm`, a read of the Bundle file and a read of the Debug Bundle, and a caller that asks which one it holds. The branch built that and then removed it. `Bundle::open(vfs, path)` takes one name and answers whatever lies at it. A path whose final extension is the extension of a Bundle file names that file. Any other path names a location, where the Debug Bundle answers, and the Bundle file beside it answers when no Debug Bundle lies there.
- The reason is that the artifact is a property of the path that the caller chooses and not of the value that answers. Two reads of one Bundle produce two values that a caller cannot tell apart and must not tell apart, so a form on the value would store a fact about the caller's choice in the wrong place. The tool expresses `--debug`, `--release` and `--both` by choosing a path, and `--both` opens two paths. One type turns those flags into the artifact to read, and `inspect` and `validate` both read through it, so a flag means one thing wherever it is given.
- `--both` marks a Member whose payloads differ. The mark compares `Bundle::payload_hash`, which hashes the payload as its processor wrote it and before storage, so two artifacts that differ only in how the file stores a Member hold the same payload. The spec said `stored`, which reads as storage. The comparison is of payloads, and the tool now says so.
- The tool therefore keeps its own path algebra for the two artifacts, its own gatekeepers that refuse an artifact that the Output Tree does not hold, and its own header line that names the artifact that it read. `assets` names no form, no error of it names an absent artifact, and no reader asks a Bundle which artifact it came from.
- The default read of a Bundle Name opens the location, so a Debug Bundle answers when one lies there. The spec asked for the opposite order in `inspect` and `validate`. The branch follows the transparency rule instead, and the header of every report names the artifact, so a reader never guesses which artifact the numbers describe.
- Freshness is the one fact that a Bundle cannot give, because only a Debug Bundle keeps a Bundle Record. The validator therefore takes a `Freshness` value: `validation::freshness` opens the Bundle Record of a Debug Bundle and answers which Members are no longer current, or that it checked no source. The validator reports the value that it receives and reads no record of its own.

## Consequences

- The `bundle-inspect` crate is gone, with its workspace member, its exemption from the no-raw-filesystem rule, and its entry in the crate list of `AGENTS.md`.
- A Bundle Name is the whole of the naming. The same string names the Bundle in every command, a name that no config answers fails before any work starts, and the tool never guesses which Bundles to cook.
- A cook that fails keeps its Kept Bundle, so the tool reports that outcome and deletes no file that a failed cook left behind.
- A watch ends when the caller stops the program, and the program installs no handler. A watch that a signal kills therefore dies with that signal and exits non-zero. A handler needs a dependency, and the workspace denies `unsafe_code`, so a libc handler is out of reach. This is deliberate: the exit code of a killed watch is the signal's, and no caller branches on it.
- A later read-only gap of `assets` becomes its own decision. The tool was the first caller that asked for one artifact of the two, and that request ended in the transparency rule rather than in a second constructor.

## Considered options

- The cook binary plus a separate inspector, which the project had. Two programs need two views of the project, two path algebras and two answers to what a Bundle Name is, and they drift. One program costs one command surface and gives one answer.
- The checks inside the binary. A check that lives in the binary can be called by nothing but the command line, so an editor or a game would write it again.
- A filter that narrows the plan itself. The sweep removes every file of the Output Tree that no planned Bundle names, so `cook hero` would delete every other Bundle of the project. The plan keeps every config and only the build takes the selection.
- A Bundle Record inside a Release Bundle. It would put a second copy of the cook's bookkeeping into the file that a game loads, and it would make the shipped bytes depend on when they were cooked. It would also buy an incremental Release cook, which this decision does not want.
- A Release validation that fails, or that reports itself as unvalidated. Either one makes a sound Bundle look broken and teaches a caller to ignore the exit code.
- A second binary that writes the machine-readable form. It doubles the command surface and lets the two forms disagree about one Bundle.
- The machine-readable form as the default. A person reads a table, and a default that every person must override is a default that every human command pays for.
- Two named constructors, `open_file` and `open_debug`, beside `open`. Three ways to do one thing, and every caller would choose before it knew whether the choice mattered.
- `open_at` beside `open`. The same three ways with a subtler difference, so a reader must read the body of both to tell them apart.
- An accessor that reports the artifact that a Bundle came from. Every caller would branch on it, and that branch is the form by another name.
