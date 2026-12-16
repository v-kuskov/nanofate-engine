// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs the Gpu integration suite against every suitable physical Gpu.
//!
//! Each test runs in its own child process by default, because a Vulkan validation error panics
//! inside the debug messenger callback, which cannot unwind across the C boundary and aborts the
//! process.
//!
//! A test that runs longer than [`TIMEOUT`] reports `timeout`. The thread that waits inside Vulkan
//! cannot be stopped, so the run that owns it ends the process instead.

#![allow(
    unsafe_code,
    reason = "the crate records raw Vulkan: every vkCmd call it makes is unsafe by the FFI, and each block carries a SAFETY comment"
)]

mod commands;
mod context;
mod framework;
mod gold;
mod shaders;
mod tests;
mod window;

use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    io::Write,
    process::{Child, ExitCode},
    sync::{Arc, mpsc::RecvTimeoutError},
    time::{Duration, Instant},
};

use crate::{
    context::{Ctx, WINDOW_SIZE},
    framework::Outcome,
    window::HiddenWindow,
};
use backend::{PhysicalGraphicsDevice, VulkanInstance, VulkanInstanceDecl};

const CHILD_FAILED: u8 = 2;
const CHILD_TIMEOUT: u8 = 3;

thread_local! {
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

/// Counts the allocations of the thread that makes them, so a test proves that a path makes none.
struct Counting;

// SAFETY: `Counting` hands every request to the System allocator unchanged, so the pointers it
// returns and the layouts it frees are the ones that allocator made, and the counter it keeps
// touches only the thread-local of the thread that allocates.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = ALLOCATIONS.try_with(|count| count.set(count.get() + 1));
        // SAFETY: the caller passes the layout it hands to a GlobalAlloc, and System allocates it.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        // SAFETY: `pointer` came from `System.alloc` with the same `layout`, which the caller
        // passes unchanged.
        unsafe { System.dealloc(pointer, layout) };
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// The number of allocations this thread made so far.
pub(crate) fn allocations() -> usize {
    ALLOCATIONS.with(Cell::get)
}

/// How long one test may run before the harness reports it as `timeout`.
const TIMEOUT: Duration = Duration::from_secs(10);

/// How long a child may outlive [`TIMEOUT`] before its parent kills it. This covers a child that
/// hangs before its test starts.
const GRACE: Duration = Duration::from_secs(1);

#[derive(Debug, Default)]
struct Options {
    only: Option<String>,
    device: usize,
    group: Option<String>,
    filter: Option<String>,
    list: bool,
    no_isolate: bool,
}

fn main() -> ExitCode {
    let options = parse();
    install_logger();
    framework::install_panic_hook();
    if options.list {
        for test in framework::select(
            framework::registry(),
            options.group.as_deref(),
            options.filter.as_deref(),
        ) {
            println!("{}::{}", test.group, test.name);
        }
        return ExitCode::SUCCESS;
    }
    match options.only.clone() {
        Some(name) => run_one(&name, options.device),
        None if options.no_isolate => run_in_process(&options),
        None => run_isolated(&options),
    }
}

fn install_logger() {
    static LOGGER: StderrLogger = StderrLogger;
    log::set_logger(&LOGGER).expect("the logger is installed once");
    log::set_max_level(log::LevelFilter::Info);
}

struct StderrLogger;

impl log::Log for StderrLogger {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &log::Record<'_>) {
        eprintln!("[{}] {}", record.level(), record.args());
    }

    fn flush(&self) {}
}

fn parse() -> Options {
    let mut options = Options::default();
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--only" => options.only = Some(value(&mut arguments, "--only")),
            "--device" => {
                options.device = value(&mut arguments, "--device")
                    .parse()
                    .expect("--device takes an index")
            }
            "--filter" => options.filter = Some(value(&mut arguments, "--filter")),
            "--group" => options.group = Some(value(&mut arguments, "--group")),
            "--list" => options.list = true,
            "--no-isolate" => options.no_isolate = true,
            other => panic!("unknown argument '{other}'"),
        }
    }
    options
}

fn value(arguments: &mut impl Iterator<Item = String>, flag: &str) -> String {
    arguments
        .next()
        .unwrap_or_else(|| panic!("{flag} needs a value"))
}

fn open_instance() -> Arc<VulkanInstance> {
    VulkanInstance::new(VulkanInstanceDecl::new("backend-test").debug())
        .expect("the Vulkan Instance opens")
}

/// Opens the Vulkan Instance a test presents through, over the surface of `window`.
fn open_presenting_instance(window: &HiddenWindow) -> Arc<VulkanInstance> {
    VulkanInstance::new(
        VulkanInstanceDecl::new("backend-test")
            .debug()
            .handle(window.handle()),
    )
    .expect("the presenting Vulkan Instance opens")
}

fn suitable_devices(instance: &VulkanInstance) -> Vec<PhysicalGraphicsDevice<'_>> {
    let devices = instance
        .physical_graphics_devices()
        .expect("the physical Gpus enumerate");
    if devices.is_empty() {
        eprintln!("no suitable device");
        #[expect(
            clippy::disallowed_methods,
            reason = "a run without a suitable device must end with a failing exit code, and this \
                      helper returns the device list instead of an ExitCode"
        )]
        std::process::exit(1);
    }
    devices
}

fn run_one(name: &str, device_index: usize) -> ExitCode {
    let test = framework::registry()
        .iter()
        .find(|test| test.name == name)
        .unwrap_or_else(|| panic!("no test named '{name}'"));
    let window = HiddenWindow::open(WINDOW_SIZE);
    let instance = open_presenting_instance(&window);
    let devices = suitable_devices(&instance);
    let physical = devices
        .get(device_index)
        .unwrap_or_else(|| panic!("no suitable device at index {device_index}"));
    let device = instance
        .create_graphics_device(physical)
        .expect("the Graphics Device opens");
    let context = Ctx::new(Arc::clone(&instance), physical, Arc::clone(&device), window);
    let watched = watch(test.name);
    let outcome = framework::run(test, &context);
    drop(watched);
    match outcome {
        Outcome::Ok => println!("{}: ok", test.name),
        Outcome::Fail => println!("{}: fail", test.name),
    }
    std::io::stdout().flush().expect("stdout flushes");
    match outcome {
        Outcome::Ok => ExitCode::SUCCESS,
        Outcome::Fail => ExitCode::from(CHILD_FAILED),
    }
}

fn run_isolated(options: &Options) -> ExitCode {
    let instance = open_instance();
    let devices = suitable_devices(&instance);
    let tests = framework::select(
        framework::registry(),
        options.group.as_deref(),
        options.filter.as_deref(),
    );
    let executable = std::env::current_exe().expect("the test executable is known");
    let mut summary = Summary::default();
    for (index, physical) in devices.iter().enumerate() {
        println!("***** {} *****", physical.info());
        for test in &tests {
            println!("{}: running", test.name);
            std::io::stdout().flush().expect("stdout flushes");
            let mut child = std::process::Command::new(&executable)
                .arg("--only")
                .arg(test.name)
                .arg("--device")
                .arg(index.to_string())
                .spawn()
                .expect("the child process spawns");
            match end_of(&mut child) {
                Ended::Code(0) => summary.ok += 1,
                Ended::Code(code) if code == i32::from(CHILD_FAILED) => summary.fail += 1,
                Ended::Code(code) if code == i32::from(CHILD_TIMEOUT) => summary.timeout += 1,
                Ended::Code(_) | Ended::Signal => {
                    println!("{}: aborted", test.name);
                    summary.aborted += 1;
                }
                Ended::Killed => {
                    println!("{}: timeout", test.name);
                    summary.timeout += 1;
                }
            }
            std::io::stdout().flush().expect("stdout flushes");
        }
    }
    summary.report(devices.len())
}

/// How a child process ended.
enum Ended {
    /// The child exited with this code.
    Code(i32),
    /// The child ended on a signal.
    Signal,
    /// The child outlived [`TIMEOUT`] and was killed.
    Killed,
}

/// Waits for `child`, and kills it once it outlives [`TIMEOUT`] by [`GRACE`].
fn end_of(child: &mut Child) -> Ended {
    let deadline = Instant::now() + TIMEOUT + GRACE;
    loop {
        match child.try_wait().expect("the child is waited on") {
            Some(status) => {
                return match status.code() {
                    Some(code) => Ended::Code(code),
                    None => Ended::Signal,
                };
            }
            None if Instant::now() >= deadline => {
                child.kill().expect("the child is killed");
                child.wait().expect("the killed child is reaped");
                return Ended::Killed;
            }
            None => std::thread::sleep(Duration::from_millis(5)),
        }
    }
}

fn run_in_process(options: &Options) -> ExitCode {
    let window = HiddenWindow::open(WINDOW_SIZE);
    let instance = open_presenting_instance(&window);
    let devices = suitable_devices(&instance);
    let tests = framework::select(
        framework::registry(),
        options.group.as_deref(),
        options.filter.as_deref(),
    );
    let mut summary = Summary::default();
    let mut window = Some(window);
    for physical in &devices {
        println!("***** {} *****", physical.info());
        let device = instance
            .create_graphics_device(physical)
            .expect("the Graphics Device opens");
        let context = Ctx::new(
            Arc::clone(&instance),
            physical,
            Arc::clone(&device),
            window
                .take()
                .expect("one hidden Window is opened, because winit allows one Event Loop"),
        );
        for test in &tests {
            println!("{}: running", test.name);
            std::io::stdout().flush().expect("stdout flushes");
            let watched = watch(test.name);
            let outcome = framework::run(test, &context);
            drop(watched);
            match outcome {
                Outcome::Ok => {
                    println!("{}: ok", test.name);
                    summary.ok += 1;
                }
                Outcome::Fail => {
                    println!("{}: fail", test.name);
                    summary.fail += 1;
                }
            }
        }
    }
    summary.report(devices.len())
}

#[derive(Debug, Default)]
struct Summary {
    ok: usize,
    fail: usize,
    aborted: usize,
    timeout: usize,
}

impl Summary {
    fn report(&self, devices: usize) -> ExitCode {
        let total = self.ok + self.fail + self.aborted + self.timeout;
        println!("***** summary *****");
        println!(
            "{total} tests on {devices} device(s): {} ok, {} failed, {} aborted, {} timed out",
            self.ok, self.fail, self.aborted, self.timeout
        );
        if self.fail + self.aborted + self.timeout == 0 {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }
    }
}

/// Reports the test named `name` as `timeout` and ends the process when it runs past [`TIMEOUT`].
///
/// Dropping the returned value cancels the watch. A thread that waits inside Vulkan cannot be
/// stopped, so the process that owns it ends instead, and the parent of an isolated child reads
/// [`CHILD_TIMEOUT`] from its exit code.
#[expect(
    clippy::disallowed_methods,
    reason = "a test that waits inside Vulkan cannot be stopped, so the run that owns it ends the \
              process and its parent reads the timeout exit code"
)]
fn watch(name: &str) -> std::sync::mpsc::Sender<()> {
    let (done, cancelled) = std::sync::mpsc::channel::<()>();
    let name = name.to_owned();
    std::thread::spawn(move || {
        if let Err(RecvTimeoutError::Timeout) = cancelled.recv_timeout(TIMEOUT) {
            println!("{name}: timeout");
            std::io::stdout().flush().expect("stdout flushes");
            std::process::exit(i32::from(CHILD_TIMEOUT));
        }
    });
    done
}
