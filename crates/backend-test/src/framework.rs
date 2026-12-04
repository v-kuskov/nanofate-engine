use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::Mutex,
};

use crate::context::Ctx;

/// One integration test: the name the runner selects it by, the group it belongs to, and the
/// function that exercises the Gpu.
pub struct Test {
    /// The bare name used by `--only`, `--filter` and the report.
    pub name: &'static str,
    /// The area that owns the test.
    pub group: &'static str,
    /// The test body.
    pub run: fn(&Ctx<'_>),
}

impl Test {
    /// A test named `name` in `group`, running `run`.
    #[must_use]
    pub const fn new(name: &'static str, group: &'static str, run: fn(&Ctx<'_>)) -> Self {
        Self { name, group, run }
    }
}

/// Whether a test passed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The test returned without panicking.
    Ok,
    /// The test panicked.
    Fail,
}

static CURRENT: Mutex<&str> = Mutex::new("");

/// Every test in the suite.
pub fn registry() -> &'static [Test] {
    crate::tests::registry()
}

/// The tests of `tests` that belong to `group` and whose name or group contains `filter`.
pub fn select<'a>(tests: &'a [Test], group: Option<&str>, filter: Option<&str>) -> Vec<&'a Test> {
    tests
        .iter()
        .filter(|test| group.is_none_or(|group| test.group == group))
        .filter(|test| {
            filter.is_none_or(|filter| test.name.contains(filter) || test.group.contains(filter))
        })
        .collect()
}

/// Installs the panic hook that names the failing test on stderr, with a backtrace when
/// `RUST_BACKTRACE` asks for one.
pub fn install_panic_hook() {
    std::panic::set_hook(Box::new(move |info| {
        let name = CURRENT.lock().map_or("", |name| *name);
        eprintln!("test '{name}': {info}");
        if std::env::var_os("RUST_BACKTRACE").is_some_and(|value| value != "0") {
            eprintln!("{}", std::backtrace::Backtrace::force_capture());
        }
    }));
}

/// Runs `test` against `context`, catching its panic.
pub fn run(test: &Test, context: &Ctx<'_>) -> Outcome {
    if let Ok(mut current) = CURRENT.lock() {
        *current = test.name;
    }
    match catch_unwind(AssertUnwindSafe(|| (test.run)(context))) {
        Ok(()) => Outcome::Ok,
        Err(_) => Outcome::Fail,
    }
}
