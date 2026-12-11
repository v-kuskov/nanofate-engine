// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs the Gpu integration suite against every suitable physical Gpu.
//!
//! Each test runs in its own child process by default, because a Vulkan validation error panics
//! inside the debug messenger callback, which cannot unwind across the C boundary and aborts the
//! process.

mod context;
mod framework;
mod gold;
mod shaders;
mod tests;

use std::{io::Write, process::ExitCode, sync::Arc};

use crate::{context::Ctx, framework::Outcome};
use backend::{PhysicalGraphicsDevice, VulkanInstance, VulkanInstanceDecl};

const CHILD_FAILED: u8 = 2;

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

fn suitable_devices(instance: &Arc<VulkanInstance>) -> Vec<PhysicalGraphicsDevice<'_>> {
    let devices = instance
        .physical_graphics_devices()
        .expect("the physical Gpus enumerate");
    if devices.is_empty() {
        eprintln!("no suitable device");
        #[allow(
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
    let instance = open_instance();
    let devices = suitable_devices(&instance);
    let physical = devices
        .get(device_index)
        .unwrap_or_else(|| panic!("no suitable device at index {device_index}"));
    let device = instance
        .create_graphics_device(physical)
        .expect("the Graphics Device opens");
    let context = Ctx::new(&instance, physical, &device);
    let outcome = framework::run(test, &context);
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
            let status = std::process::Command::new(&executable)
                .arg("--only")
                .arg(test.name)
                .arg("--device")
                .arg(index.to_string())
                .status()
                .expect("the child process spawns");
            match status.code() {
                Some(0) => summary.ok += 1,
                Some(code) if code == i32::from(CHILD_FAILED) => summary.fail += 1,
                _ => {
                    println!("{}: aborted", test.name);
                    summary.aborted += 1;
                }
            }
        }
    }
    summary.report(devices.len())
}

fn run_in_process(options: &Options) -> ExitCode {
    let instance = open_instance();
    let devices = suitable_devices(&instance);
    let tests = framework::select(
        framework::registry(),
        options.group.as_deref(),
        options.filter.as_deref(),
    );
    let mut summary = Summary::default();
    for physical in &devices {
        println!("***** {} *****", physical.info());
        let device = instance
            .create_graphics_device(physical)
            .expect("the Graphics Device opens");
        let context = Ctx::new(&instance, physical, &device);
        for test in &tests {
            match framework::run(test, &context) {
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
}

impl Summary {
    fn report(&self, devices: usize) -> ExitCode {
        let total = self.ok + self.fail + self.aborted;
        println!("***** summary *****");
        println!(
            "{total} tests on {devices} device(s): {} ok, {} failed, {} aborted",
            self.ok, self.fail, self.aborted
        );
        if self.fail + self.aborted == 0 {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }
    }
}
