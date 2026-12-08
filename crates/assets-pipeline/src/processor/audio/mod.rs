//! Turns audio content into audio assets.

mod opus;
mod pcm;
mod resample;

pub use opus::*;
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

/// Folds `frames` to the channels that `channel` names, and returns them with
/// their Channel Count.
pub(super) fn fold(frames: &[i16], source_channel_count: u16, channel: Channel) -> (Vec<i16>, u16) {
    let source = usize::from(source_channel_count);
    match channel {
        Channel::Source => (frames.to_vec(), source_channel_count),
        Channel::Mono => (frames.chunks_exact(source).map(average).collect(), 1),
        Channel::Stereo if source == 1 => (
            frames.iter().flat_map(|&sample| [sample, sample]).collect(),
            2,
        ),
        Channel::Stereo if source == 2 => (frames.to_vec(), 2),
        Channel::Stereo => (
            frames
                .chunks_exact(source)
                .flat_map(|frame| [frame[0], frame[1]])
                .collect(),
            2,
        ),
    }
}

/// Returns the mean of the samples of one frame.
fn average(frame: &[i16]) -> i16 {
    let count = frame.len() as i64;
    let sum: i64 = frame.iter().map(|&sample| i64::from(sample)).sum();
    i16::try_from((sum + count / 2) / count).expect("the mean of 16-bit samples is a 16-bit sample")
}
