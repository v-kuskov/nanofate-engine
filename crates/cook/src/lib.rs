// SPDX-License-Identifier: GPL-3.0-or-later

//! The cook tool: the Bundles of a project, what they hold, and what is wrong
//! with them.
//!
//! Every job of the tool is a function of this library, so a caller that is not
//! a command line reads a Bundle through the same code: it builds the
//! [Request](inspect::Request) of the job, receives the
//! [Document](inspect::Document) that the job gives, and prints that document in
//! the form that it wants. A [Project](project::Project) mounts the project root
//! that every job reads.
//!
//! The binary beside this library holds the command line alone: the arguments,
//! the exit code and the stream that each form of the output goes to.

#![warn(missing_docs)]

mod error;
pub mod inspect;
pub mod json;
pub mod logger;
pub mod project;
pub mod report;
mod resolve;
mod table;
pub mod validate;
mod view;
pub mod watch;

pub use error::ToolError;
pub use resolve::prepare_cook;
