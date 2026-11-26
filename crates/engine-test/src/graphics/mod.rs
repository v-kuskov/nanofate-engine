mod backend;

use std::io::{self, Write};
use std::panic::{self, AssertUnwindSafe};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

static TEST_NAME: Mutex<Option<&'static str>> = Mutex::new(None);

use ::backend::vulkan::{Device, Instance, VulkanDecl};

pub type TestFn = fn(&Arc<Device>);

pub fn run() -> ExitCode {
    install_panic_hook();
    let instance = match Instance::new(VulkanDecl::new("dcrawl", "engine-test").debug()) {
        Ok(instance) => instance,
        Err(error) => {
            eprintln!("instance: {error}");
            return ExitCode::FAILURE;
        }
    };
    let devices = match instance.devices() {
        Ok(devices) => devices,
        Err(error) => {
            eprintln!("devices: {error}");
            return ExitCode::FAILURE;
        }
    };
    if devices.is_empty() {
        println!("no devices");
        return ExitCode::SUCCESS;
    }
    for physical in &devices {
        println!("***** {} ****", physical.info());
        let device = match instance.clone().create_device(physical) {
            Ok(device) => device,
            Err(error) => {
                eprintln!("device: {error}");
                return ExitCode::FAILURE;
            }
        };
        for &(name, test) in self::backend::tests() {
            if !report(name, || test(&device)) {
                return ExitCode::FAILURE;
            }
        }
    }
    ExitCode::SUCCESS
}

fn report(name: &'static str, test: impl FnOnce()) -> bool {
    TEST_NAME.lock().unwrap().replace(name);
    print!("{name}: ");
    let _ = io::stdout().flush();
    let outcome = panic::catch_unwind(AssertUnwindSafe(test));
    TEST_NAME.lock().unwrap().take();
    match outcome {
        Err(_) => {
            println!("fail");
            false
        }
        Ok(()) => {
            println!("ok");
            true
        }
    }
}

fn install_panic_hook() {
    let default_hook = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        if let Some(name) = *TEST_NAME.lock().unwrap() {
            let message = info
                .payload_as_str()
                .unwrap_or("<non-string panic payload>");
            eprintln!("test '{name}': {message}");
        }
        default_hook(info);
    }));
}
