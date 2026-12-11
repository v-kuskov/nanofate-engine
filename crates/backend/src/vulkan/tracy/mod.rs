// SPDX-License-Identifier: GPL-3.0-or-later

//! Reports Gpu timing and Frame boundaries to Tracy.
//!
//! The feature `tracy` compiles the Tracy client in. Without it every call is a no-op, so the
//! backend pays nothing for the integration.

#[cfg(not(feature = "tracy"))]
mod disabled;
#[cfg(feature = "tracy")]
mod enabled;

#[cfg(not(feature = "tracy"))]
pub(crate) use disabled::{Context, Span, frame_mark, is_connected, start};
#[cfg(feature = "tracy")]
pub(crate) use enabled::{Context, Span, frame_mark, is_connected, start};
