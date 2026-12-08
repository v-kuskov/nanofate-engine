//! Turns audio content into audio assets.

mod pcm;
mod resample;

pub use pcm::*;

/// Which channels a processor writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Channel {
    /// The Channel Count of the content, unchanged.
    #[default]
    Source,
    /// One channel, every source channel folded into it.
    Mono,
    /// Two channels.
    Stereo,
}
