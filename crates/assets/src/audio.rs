// SPDX-License-Identifier: GPL-3.0-or-later

//! Audio payloads.

use speedy::{Readable, Writable};
use uuid::uuid;

use crate::Asset;

/// One sound, either encoded as Opus packets or kept as frames.
///
/// Each variant carries every fact the runtime needs to play it, because the
/// payload has no container to carry them.
#[derive(Debug, Clone, PartialEq, Eq, Readable, Writable)]
pub enum AudioAsset {
    /// Encoded Opus packets.
    ///
    /// The counts are in the frames a decoder writes at 48000 Hz. The variant
    /// carries no rate, and a decoder writes 48000 Hz by default, so the counts
    /// name the run that a decoder produces.
    Opus {
        /// Number of sample runs that one frame holds: one for mono, two for
        /// stereo. The decoder needs it to size its output.
        channel_count: u16,
        /// Frames the decoder discards from the head, as the encoder reports
        /// them, counted at 48000 Hz. Without it the sound starts with silence.
        pre_skip: u32,
        /// Frames per channel the source holds, counted at 48000 Hz, which trims
        /// the padding of the tail.
        frame_count: u32,
        /// Encoded packets, in playback order.
        packets: Vec<Vec<u8>>,
    },
    /// Interleaved 16-bit frames.
    Pcm {
        /// Frames per channel that one second holds.
        sample_rate: u32,
        /// Number of sample runs that one frame holds: one for mono, two for
        /// stereo.
        channel_count: u16,
        /// Interleaved samples, frame by frame. The run holds `channel_count`
        /// samples per frame.
        frames: Vec<i16>,
    },
}

impl Asset for AudioAsset {
    const TYPE: uuid::Uuid = uuid!("36badb96-d455-42da-bc5a-0ba846db4f1a");

    const VERSION: u32 = 1;
}
