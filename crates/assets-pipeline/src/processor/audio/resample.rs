// SPDX-License-Identifier: GPL-3.0-or-later

//! Resamples interleaved frames.

use rubato::{
    Resampler, SincFixedIn, SincInterpolationParameters, SincInterpolationType, WindowFunction,
};

/// Frames per channel that the resampler takes in one step.
const CHUNK_SIZE: usize = 1024;
/// Number of taps of the sinc filter.
const SINC_LEN: usize = 128;
/// Cutoff of the sinc filter, as a fraction of the Nyquist frequency.
const F_CUTOFF: f32 = 0.95;
/// Number of tables that the interpolator holds.
const OVERSAMPLING_FACTOR: usize = 128;
/// One full scale of a 16-bit sample, so the resampler works on [-1.0, 1.0].
const FULL_SCALE: f32 = 32768.0;

/// Resamples interleaved 16-bit `frames` from `source` to `target` Hz.
///
/// `frames` holds `channel_count` interleaved samples per frame. The result
/// holds the same Channel Count and exactly `(frame_count * target / source)`
/// frames per channel, rounded to the nearest frame.
///
/// The result starts at the first frame of the input. The interpolator reads a
/// window that is centered on the frame it writes, so it adds no delay. It still
/// reports a delay of half a window, and discarding that many frames would cut
/// the head of the source.
///
/// The filter runs on after the input ends, so the result holds the whole
/// predicted run.
pub(super) fn resample(frames: &[i16], source: u32, target: u32, channel_count: u16) -> Vec<i16> {
    let channels = usize::from(channel_count);
    let input_frames = frames.len() / channels;
    let ratio = f64::from(target) / f64::from(source);
    let predicted = (input_frames as f64 * ratio).round() as usize;

    let parameters = SincInterpolationParameters {
        sinc_len: SINC_LEN,
        f_cutoff: F_CUTOFF,
        oversampling_factor: OVERSAMPLING_FACTOR,
        interpolation: SincInterpolationType::Linear,
        window: WindowFunction::Blackman2,
    };
    let mut resampler = SincFixedIn::<f32>::new(ratio, 1.0, parameters, CHUNK_SIZE, channels)
        .expect("the resampler takes a nonzero channel count");

    let mut output: Vec<Vec<f32>> = vec![Vec::with_capacity(predicted); channels];
    let mut position = 0;
    while position < input_frames || output[0].len() < predicted {
        let step = resampler.input_frames_next();
        let count = step.min(input_frames.saturating_sub(position));
        let block = if count == 0 {
            let block = resampler
                .process_partial::<Vec<f32>>(None, None)
                .expect("the resampler flushes");
            if block.first().is_none_or(|channel| channel.is_empty()) {
                break;
            }
            block
        } else {
            let input: Vec<Vec<f32>> = (0..channels)
                .map(|channel| channel_samples(frames, channels, channel, position, count))
                .collect();
            if count == step {
                resampler.process(&input, None)
            } else {
                resampler.process_partial(Some(&input), None)
            }
            .expect("the resampler takes the input length")
        };
        append(&mut output, block);
        position += count;
    }

    let mut samples = Vec::with_capacity(predicted * channels);
    for frame in 0..predicted {
        for channel in &output {
            let sample = channel.get(frame).copied().unwrap_or(0.0);
            samples.push(to_i16(sample));
        }
    }
    samples
}

/// Returns `count` samples of `channel`, starting at frame `start`, in the range
/// of the resampler.
fn channel_samples(
    frames: &[i16],
    channels: usize,
    channel: usize,
    start: usize,
    count: usize,
) -> Vec<f32> {
    (start..start + count)
        .map(|frame| f32::from(frames[frame * channels + channel]) / FULL_SCALE)
        .collect()
}

/// Appends every channel of `block` to `output`.
fn append(output: &mut [Vec<f32>], block: Vec<Vec<f32>>) {
    for (channel, samples) in output.iter_mut().zip(block) {
        channel.extend_from_slice(&samples);
    }
}

/// Converts one resampled sample to 16 bits, and clamps it so it cannot wrap.
fn to_i16(sample: f32) -> i16 {
    let scaled = (sample * FULL_SCALE).round();
    scaled.clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16
}
