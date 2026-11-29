# Engine Test

Graphics integration-test suite. Runs against live GPUs: enumerates every capable Physical Gpu through the backend and runs the test set on each.

## Language

**Graphics Runner**:
The test entry point. Opens one debug Vulkan Instance, then runs the test set on each Gpu.
_Avoid_: harness

**Output Contract**:
The report format: `***** <gpu name> ****` per Gpu, `<test>: ok|fail` per test, `no devices` when none is found.
_Avoid_: report format

**Failure Report**:
On a panic, the run writes the in-flight test name, the message, and the call stack to stderr, marks the test fail, and stops.
_Avoid_: panic hook, crash report

**Debug Messenger Trap**:
A Vulkan ERROR panics in the backend debug callback. The panic cannot cross the FFI boundary, so the process aborts instead of unwinding.
_Avoid_: validation failure
