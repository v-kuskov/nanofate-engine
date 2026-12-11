// SPDX-License-Identifier: GPL-3.0-or-later

//! The no-op Tracy integration a build without the feature uses.

use crate::vulkan::GraphicsDevice;

/// A Gpu context Tracy would draw Zones on.
#[derive(Clone)]
pub(crate) struct Context;

impl Context {
    pub(crate) fn new(_: &std::sync::Arc<GraphicsDevice>, _: f64, _: u64) -> Self {
        Self
    }

    pub(crate) fn is_active(&self) -> bool {
        false
    }

    pub(crate) fn span(&self, _: &str, _: u16, _: u16) -> Span {
        Span
    }

    pub(crate) fn sync(&self, _: u64, _: u64) {}

    pub(crate) fn upload(&self, _: u16, _: u64, _: u64) {}
}

/// One Zone Tracy would draw.
#[derive(Clone)]
pub(crate) struct Span;

impl Span {
    pub(crate) fn inactive() -> Self {
        Self
    }

    pub(crate) fn generation(&self) -> u64 {
        0
    }

    pub(crate) fn is_active(&self) -> bool {
        false
    }

    pub(crate) fn end(&self) {}
}

pub(crate) fn frame_mark() {}

pub(crate) fn is_connected() -> bool {
    false
}

pub(crate) fn start() {}
