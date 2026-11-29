# Engine Test

Graphics integration-test suite. Runs against live GPUs: enumerates every capable physical device through the backend and executes the test set on each.

## Language

**Graphics Runner**:
The test entry point; creates one debug Instance, iterates devices, and runs the registered tests per device.
_Avoid_: harness, test main

**TestFn**:
A registered test: a named function receiving the `Arc<Device>` under test.
_Avoid_: test case

**Test Registry**:
The static list in `backend::tests()` pairing test names with TestFns; the single place a new test is added.
_Avoid_: test list

**Output Contract**:
The stdout format: `***** <gpu name> ****` per device, `<test>: ok|fail` per test, `no devices` when none found.
_Avoid_: report format

**Panic Hook**:
The installed hook that writes `test '<name>': <message>` and a call stack to stderr, tagging the in-flight test for the failure path.
_Avoid_: abort handler

**In-Flight Test**:
The currently running test, tracked in a global so the panic hook and the runner can attribute a panic to it.
_Avoid_: current test

**Debug Messenger Trap**:
A Vulkan ERROR panics inside the backend debug callback; the panic cannot cross the FFI boundary, so the process aborts instead of unwinding into the runner.
_Avoid_: validation failure
