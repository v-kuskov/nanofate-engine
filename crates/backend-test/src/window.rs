// SPDX-License-Identifier: GPL-3.0-or-later

//! The hidden Window a test presents to.
//!
//! A Swapchain needs a surface, and a surface needs a native Window, so a test that exercises the
//! present path opens one. winit allows one Event Loop per process, so these tests need the
//! default isolation of one child process per test.

use std::time::Duration;

use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop},
    platform::pump_events::EventLoopExtPumpEvents,
    window::{Window, WindowId},
};

/// How long one event pump waits for the Window to answer.
const TIMEOUT: Duration = Duration::from_millis(2);

/// How many event pumps one wait lasts before it reports a Window that never answered.
const ATTEMPTS: usize = 500;

/// A hidden Window and the Event Loop that owns it.
pub struct HiddenWindow {
    event_loop: EventLoop<()>,
    window: Window,
}

impl HiddenWindow {
    /// Opens a hidden Window of `size`.
    ///
    /// # Panics
    ///
    /// When the process already holds an Event Loop, and when the Window does not open.
    pub fn open(size: PhysicalSize<u32>) -> Self {
        let mut event_loop =
            EventLoop::new().expect("the winit Event Loop opens on the main thread");
        let mut opener = Opener { size, window: None };
        for _ in 0..ATTEMPTS {
            event_loop.pump_app_events(Some(TIMEOUT), &mut opener);
            if let Some(window) = opener.window.take() {
                return Self { event_loop, window };
            }
        }
        panic!("the winit Window opens");
    }

    /// The Window a Vulkan surface is created over.
    pub fn handle(&self) -> &Window {
        &self.window
    }

    /// Resizes the Window to `size`, and waits until the Window reports that size.
    pub fn resize(&mut self, size: PhysicalSize<u32>) {
        let _ = self.window.request_inner_size(size);
        let mut idle = Idle;
        for _ in 0..ATTEMPTS {
            if self.window.inner_size() == size {
                return;
            }
            self.event_loop.pump_app_events(Some(TIMEOUT), &mut idle);
        }
        panic!(
            "the Window resizes to {size:?}, but it reports {:?}",
            self.window.inner_size()
        );
    }

    /// Pumps the events the Window queued.
    pub fn pump(&mut self) {
        let mut idle = Idle;
        self.event_loop.pump_app_events(Some(TIMEOUT), &mut idle);
    }
}

/// Opens the Window the first time winit asks for one.
struct Opener {
    size: PhysicalSize<u32>,
    window: Option<Window>,
}

impl ApplicationHandler for Opener {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        self.window = Some(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title("backend-test")
                        .with_visible(false)
                        .with_inner_size(self.size),
                )
                .expect("a hidden winit Window opens"),
        );
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
}

/// Ignores every event the Window reports.
struct Idle;

impl ApplicationHandler for Idle {
    fn resumed(&mut self, _: &ActiveEventLoop) {}

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
}
