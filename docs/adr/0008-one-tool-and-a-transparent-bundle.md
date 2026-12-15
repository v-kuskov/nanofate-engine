# The Cooker is one tool, and a Bundle is transparent to the name that reaches it

We ship one `cook` program for cooking, inspecting, validating and watching, because two readers of one format drift. The Asset Script plan keeps every declared Bundle while only the build takes the Cook Selection, so a named cook writes one Bundle and leaves every other Bundle as it is. Validation derives its checks from the Bundle and the Asset Script plan, a Release Bundle keeps no Bundle Record, and the machine-readable form is an explicit `--json` flag.

## Consequences

- The `bundle-inspect` crate is gone; `cook` is a library with a thin binary, and every read of a Bundle lives in `assets`.
- The sweep removes every file of the Output Tree that no planned Bundle names; a named cook writes its Bundle and leaves the rest untouched.
- A Release Bundle keeps no Bundle Record, so validation reports that it checked no source and does not fail; freshness is a line of its own and never a Bundle Defect.
- Exit codes hold in both forms: 0 for success, 1 for a Bundle Defect or a failed cook, 2 for a usage error or tool failure. Data goes to standard output and progress to standard error.
- `Bundle::open` takes one path and answers whichever artifact lies there: a Bundle file extension names the file, any other location answers the Debug Bundle and then the Bundle beside it. `--debug`, `--release` and `--both` choose paths; `--both` compares payloads rather than storage.
- A cook, an inspection and a validation write one document; a watch writes one object per line.

## Considered options

- A separate inspector binary: two programs need two views of the project and two path algebras, and they drift.
- A `BundleForm` value or an accessor that reports the artifact: the artifact is a property of the caller's chosen path, so the tool chooses paths and the value carries no form.
- A filter that narrows the plan itself: the sweep would delete every Bundle that the named cook omitted, so the plan keeps every Bundle and only the build takes the Cook Selection.
