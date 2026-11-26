# engine-test

Integration test suite for the engine. The graphics runner creates one Vulkan instance with debug layers, then runs the test set on every device from `Instance::devices()`.

## Run

```bash
RUST_BACKTRACE=1 cargo run -p engine-test
```

`RUST_BACKTRACE=1` is required to get the call stack on panic.

## Output contract

```
***** <gpu name> ****
<test>: ok|fail
```

The runner writes `<test>: ` before the test call and appends `ok` or `fail` after it. With zero devices the runner writes `no devices` and exits 0.

## Panic behavior

| Source | Effect |
|---|---|
| Test assert | The hook writes `test '<name>': <message>` and the call stack to stderr. The runner writes `<test>: fail`, stops the run, exits 1. |
| Vulkan error, debug messenger trap in `backend::vulkan` | The panic cannot cross the FFI boundary. The process aborts. The hook writes `test '<name>': <message>` and the call stack to stderr. The stdout prefix `<test>: ` marks the in-flight test. The run stops. |
