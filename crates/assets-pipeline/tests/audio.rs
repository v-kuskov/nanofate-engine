// SPDX-License-Identifier: GPL-3.0-or-later

use std::{path::PathBuf, sync::Arc};

use assets::{AssetId, AudioAsset};
use assets_pipeline::{
    AssetImportError, AssetProcessingError,
    content::{AudioContent, AudioImporter, ContentImporter, Reads},
    dependency::DependencyContext,
    processor::{
        AudioQuality, Bitrate, Channel, ContentProcessor, OpusProcessor, OpusSampleRate,
        OpusSettings, PcmProcessor, PcmSampleRate, PcmSettings,
    },
};
use opus::{Application, Channels, Decoder, Encoder};
use speedy::Writable;
use vfs::{MemorySource, Mount, MountPoint, Vfs, VfsPath};

fn dependencies() -> DependencyContext {
    DependencyContext::new(
        VfsPath::new("/content/source.gltf").unwrap(),
        AssetId::of(&[b"source"]),
    )
}

fn pcm_settings() -> PcmSettings {
    PcmSettings {
        sample_rate: PcmSampleRate::new(48_000).unwrap(),
        channel: Channel::Source,
    }
}

fn opus_settings() -> OpusSettings {
    OpusSettings {
        sample_rate: OpusSampleRate::Hz48000,
        channel: Channel::Source,
        bitrate: Bitrate::Kbit96,
        audio_quality: AudioQuality::Quality6,
    }
}

fn writable_vfs() -> Vfs {
    let source = Arc::new(MemorySource::new());
    let mut builder = Vfs::builder("assets-pipeline-tests", "assets-pipeline").unwrap();
    builder.mount(Mount {
        point: MountPoint::new("/").unwrap(),
        sources: vec![source],
    });
    builder.build()
}

fn save(vfs: &Vfs, path: &str, data: Vec<u8>) -> VfsPath {
    let path = VfsPath::new(path).unwrap();
    vfs.save(&path, &data).unwrap();
    path
}

fn fixture(name: &str) -> Vec<u8> {
    let path = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .join("data/sound")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
}

fn import(vfs: &Vfs, name: &str) -> Result<AudioContent, AssetImportError> {
    let path = save(vfs, &format!("/sound/{name}"), fixture(name));
    AudioImporter::new(vfs).import(&path, &Reads::new())
}

fn peak(content: &AudioContent) -> u16 {
    content
        .frames()
        .iter()
        .map(|frame| frame.unsigned_abs())
        .max()
        .unwrap()
}

#[test]
fn mono_wav_imports_the_source_rate_one_channel_and_the_source_frame_count() {
    let vfs = writable_vfs();

    let content = import(&vfs, "tone_mono_44100.wav").unwrap();

    assert_eq!(content.sample_rate(), 44100);
    assert_eq!(content.channel_count(), 1);
    assert_eq!(content.frame_count(), 22050);
    assert_eq!(content.frames().len(), 22050);
}

#[test]
fn a_flac_imports_the_samples_of_its_wav_twin() {
    let vfs = writable_vfs();

    let wav = import(&vfs, "tone_mono_44100.wav").unwrap();
    let flac = import(&vfs, "tone_mono_44100.flac").unwrap();

    assert_eq!(
        flac, wav,
        "the lossless source does not import to the samples of its twin"
    );
}

#[test]
fn a_stereo_source_imports_two_channels_whose_samples_differ() {
    let vfs = writable_vfs();

    let content = import(&vfs, "tone_stereo_44100.wav").unwrap();

    assert_eq!(content.sample_rate(), 44100);
    assert_eq!(content.channel_count(), 2);
    assert_eq!(content.frame_count(), 22050);
    assert_eq!(content.frames().len(), 2 * 22050);

    let left = content.frames().iter().step_by(2).collect::<Vec<_>>();
    let right = content
        .frames()
        .iter()
        .skip(1)
        .step_by(2)
        .collect::<Vec<_>>();
    assert_ne!(left, right, "the two channels carry the same samples");
}

#[test]
fn a_24_bit_source_imports_16_bit_frames_without_wrap() {
    let vfs = writable_vfs();

    let content = import(&vfs, "tone_mono_44100_24bit.wav").unwrap();

    assert_eq!(content.sample_rate(), 44100);
    assert_eq!(content.channel_count(), 1);
    assert_eq!(content.frame_count(), 22050);
    assert!(
        content.frames().iter().any(|&frame| frame != 0),
        "the frames are all zero"
    );
    let peak = peak(&content);
    assert!(
        (16_000..=16_384).contains(&peak),
        "the peak {peak} is not the amplitude of the source"
    );
}

#[test]
fn a_source_the_vfs_cannot_read_reports_the_read_error() {
    let vfs = writable_vfs();
    let path = VfsPath::new("/sound/missing.wav").unwrap();

    let error = AudioImporter::new(&vfs)
        .import(&path, &Reads::new())
        .unwrap_err();

    assert!(matches!(
        error,
        AssetImportError::Io(ref error) if error.kind() == std::io::ErrorKind::NotFound
    ));
}

#[test]
fn a_source_that_is_not_audio_reports_unreadable() {
    let vfs = writable_vfs();
    let path = save(&vfs, "/sound/notes.txt", b"this is not audio".to_vec());

    let error = AudioImporter::new(&vfs)
        .import(&path, &Reads::new())
        .unwrap_err();

    assert!(matches!(error, AssetImportError::Unreadable));
}

#[test]
fn a_truncated_source_reports_unreadable() {
    let vfs = writable_vfs();
    let source = fixture("tone_mono_44100.wav");
    let path = save(&vfs, "/sound/truncated.wav", source[..100].to_vec());

    let error = AudioImporter::new(&vfs)
        .import(&path, &Reads::new())
        .unwrap_err();

    assert!(matches!(error, AssetImportError::Unreadable));
}

#[test]
fn a_source_holding_no_frames_reports_unreadable() {
    let vfs = writable_vfs();
    let path = save(&vfs, "/sound/empty.wav", wav_with_no_frames());

    let error = AudioImporter::new(&vfs)
        .import(&path, &Reads::new())
        .unwrap_err();

    assert!(matches!(error, AssetImportError::Unreadable));
}

#[test]
fn importing_one_fixture_twice_produces_equal_content() {
    let vfs = writable_vfs();

    let first = import(&vfs, "tone_stereo_44100.wav").unwrap();
    let second = import(&vfs, "tone_stereo_44100.wav").unwrap();

    assert_eq!(first, second);
}

fn pcm(asset: AudioAsset) -> (u32, u16, Vec<i16>) {
    let AudioAsset::Pcm {
        sample_rate,
        channel_count,
        frames,
    } = asset
    else {
        panic!("the processor wrote the Opus variant");
    };
    (sample_rate, channel_count, frames)
}

fn channel(frames: &[i16], channel_count: usize, channel: usize) -> Vec<i16> {
    frames
        .iter()
        .skip(channel)
        .step_by(channel_count)
        .copied()
        .collect()
}

/// Returns the magnitude of `frames` at `frequency`, divided by the frame count.
///
/// A sine of amplitude `a` and a whole number of cycles gives `a / 2`.
fn tone_energy(frames: &[i16], sample_rate: u32, frequency: f64) -> f64 {
    let step = std::f64::consts::TAU * frequency / f64::from(sample_rate);
    let mut real = 0.0;
    let mut imaginary = 0.0;
    for (index, &sample) in frames.iter().enumerate() {
        let phase = step * index as f64;
        real += f64::from(sample) * phase.cos();
        imaginary += f64::from(sample) * phase.sin();
    }
    real.hypot(imaginary) / frames.len() as f64
}

#[test]
fn explicit_settings_resample_a_mono_source_to_48000_hz() {
    let vfs = writable_vfs();
    let content = import(&vfs, "tone_mono_44100.wav").unwrap();

    let asset = PcmProcessor::new(pcm_settings())
        .process(Arc::new(content), &mut dependencies())
        .unwrap();

    let (sample_rate, channel_count, frames) = pcm(asset);
    assert_eq!(sample_rate, 48000);
    assert_eq!(channel_count, 1);
    assert_eq!(
        frames.len(),
        24000,
        "the frame count is not half a second at 48000 Hz",
    );
    assert!(
        frames.iter().any(|&sample| sample != 0),
        "the asset is silent"
    );
    assert!(
        tone_energy(&frames, 48000, 440.0) > 1000.0,
        "the resampled asset lost its tone"
    );
}

#[test]
fn a_stereo_source_keeps_two_channels_whose_sample_runs_differ() {
    let vfs = writable_vfs();
    let content = import(&vfs, "tone_stereo_44100.wav").unwrap();

    let asset = PcmProcessor::new(PcmSettings {
        sample_rate: PcmSampleRate::new(44100).unwrap(),
        channel: Channel::Source,
    })
    .process(Arc::new(content), &mut dependencies())
    .unwrap();

    let (sample_rate, channel_count, frames) = pcm(asset);
    assert_eq!(sample_rate, 44100);
    assert_eq!(channel_count, 2);
    assert_ne!(
        channel(&frames, 2, 0),
        channel(&frames, 2, 1),
        "the two channels carry the same samples"
    );
}

#[test]
fn folding_a_stereo_source_to_mono_keeps_both_tones() {
    let vfs = writable_vfs();
    let content = import(&vfs, "tone_stereo_44100.wav").unwrap();
    let left = channel(content.frames(), 2, 0);
    let right = channel(content.frames(), 2, 1);

    let asset = PcmProcessor::new(PcmSettings {
        sample_rate: PcmSampleRate::new(44100).unwrap(),
        channel: Channel::Mono,
    })
    .process(Arc::new(content), &mut dependencies())
    .unwrap();

    let (_, channel_count, frames) = pcm(asset);
    assert_eq!(channel_count, 1);
    assert_eq!(frames.len(), left.len());
    assert_ne!(frames, left, "the folded channel is the left channel");
    assert_ne!(frames, right, "the folded channel is the right channel");
    // The source carries 440 Hz on the left and 880 Hz on the right, at half
    // of full scale. The mean of both channels is at a quarter of full scale,
    // so each tone is at 8192 / 2 in the magnitude of the folded channel.
    assert!(
        tone_energy(&frames, 44100, 440.0) > 2000.0,
        "the folded channel dropped the left tone"
    );
    assert!(
        tone_energy(&frames, 44100, 880.0) > 2000.0,
        "the folded channel dropped the right tone"
    );
}

#[test]
fn a_lower_sample_rate_halves_the_frame_count() {
    let vfs = writable_vfs();
    let content = import(&vfs, "tone_mono_44100.wav").unwrap();

    let asset = PcmProcessor::new(PcmSettings {
        sample_rate: PcmSampleRate::new(22050).unwrap(),
        ..pcm_settings()
    })
    .process(Arc::new(content), &mut dependencies())
    .unwrap();

    let (sample_rate, channel_count, frames) = pcm(asset);
    assert_eq!(sample_rate, 22050);
    assert_eq!(channel_count, 1);
    assert_eq!(frames.len(), 11025);
}

#[test]
fn a_source_at_the_target_rate_keeps_its_frames() {
    let vfs = writable_vfs();
    let content = import(&vfs, "tone_stereo_48000.flac").unwrap();
    let source = content.frames().to_vec();

    let asset = PcmProcessor::new(PcmSettings {
        sample_rate: PcmSampleRate::new(48000).unwrap(),
        channel: Channel::Source,
    })
    .process(Arc::new(content), &mut dependencies())
    .unwrap();

    let (sample_rate, channel_count, frames) = pcm(asset);
    assert_eq!(sample_rate, 48000);
    assert_eq!(channel_count, 2);
    assert_eq!(frames, source, "the matching rate was resampled anyway");
}

#[test]
fn resampling_keeps_the_source_start_and_the_source_tail() {
    let vfs = writable_vfs();
    let content = import(&vfs, "tone_mono_44100.wav").unwrap();
    let source = content.frames().to_vec();

    let asset = PcmProcessor::new(pcm_settings())
        .process(Arc::new(content), &mut dependencies())
        .unwrap();
    let (_, _, frames) = pcm(asset);

    // A run that started with the transient of the resampler would lag the
    // source, so the tone would sit at another phase.
    for (index, &sample) in frames.iter().enumerate().take(1000).skip(200) {
        let source_index = (index as f64 * 44100.0 / 48000.0).round() as usize;
        let difference = i32::from(sample) - i32::from(source[source_index]);
        assert!(
            difference.abs() < 3000,
            "frame {index} differs from the source by {difference}"
        );
    }

    let tail = &frames[frames.len() - 1000..];
    assert!(
        tone_energy(tail, 48000, 440.0) > 4000.0,
        "the tail of the run is silence",
    );
}

#[test]
fn a_content_with_no_channels_counts_no_frames() {
    let content = AudioContent::new(44100, 0, vec![0, 0, 0]);

    assert_eq!(content.frame_count(), 0);
}

#[test]
fn a_pcm_sample_rate_of_zero_is_not_a_rate() {
    assert!(PcmSampleRate::new(0).is_none());
    assert_eq!(PcmSampleRate::new(48000).unwrap().hertz(), 48000);
}

#[test]
fn content_with_no_frames_reports_empty() {
    let content = AudioContent::new(44100, 1, Vec::new());

    let error = PcmProcessor::new(pcm_settings())
        .process(Arc::new(content), &mut dependencies())
        .unwrap_err();

    assert!(matches!(error, AssetProcessingError::Empty), "{error:?}");
}

/// Returns a RIFF/WAVE source that carries a format and an empty data chunk.
fn wav_with_no_frames() -> Vec<u8> {
    let mut data = Vec::new();
    data.extend_from_slice(b"RIFF");
    data.extend_from_slice(&36u32.to_le_bytes());
    data.extend_from_slice(b"WAVE");
    data.extend_from_slice(b"fmt ");
    data.extend_from_slice(&16u32.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&44100u32.to_le_bytes());
    data.extend_from_slice(&88200u32.to_le_bytes());
    data.extend_from_slice(&2u16.to_le_bytes());
    data.extend_from_slice(&16u16.to_le_bytes());
    data.extend_from_slice(b"data");
    data.extend_from_slice(&0u32.to_le_bytes());
    data
}

/// The longest frame the decoder writes is 120 ms, which is 5760 samples per
/// channel at 48000 Hz.
const DECODED_FRAME: usize = 5760;

/// The largest packet the codec writes.
const PACKET_LIMIT: usize = 1275;

fn opus(asset: AudioAsset) -> (u16, u32, u32, Vec<Vec<u8>>) {
    let AudioAsset::Opus {
        channel_count,
        pre_skip,
        frame_count,
        packets,
    } = asset
    else {
        panic!("the processor wrote the PCM variant");
    };
    (channel_count, pre_skip, frame_count, packets)
}

/// Decodes every packet at 48000 Hz and returns the interleaved frames the
/// decoder wrote, before any trim.
fn decoded_frames(packets: &[Vec<u8>], channel_count: u16) -> Vec<i16> {
    let channels = match channel_count {
        1 => Channels::Mono,
        2 => Channels::Stereo,
        count => panic!("the asset holds {count} channels"),
    };
    let mut decoder = Decoder::new(48000, channels).unwrap();
    let mut buffer = vec![0; DECODED_FRAME * usize::from(channel_count)];
    let mut frames = Vec::new();
    for packet in packets {
        let count = decoder.decode(packet, &mut buffer, false).unwrap();
        frames.extend_from_slice(&buffer[..count * usize::from(channel_count)]);
    }
    frames
}

/// Cuts the pre-skip of the head and the padding of the tail, so the result
/// holds exactly `frame_count` frames per channel.
fn trim(frames: &[i16], channel_count: u16, pre_skip: u32, frame_count: u32) -> Vec<i16> {
    let channels = usize::from(channel_count);
    let start = usize::try_from(pre_skip).unwrap() * channels;
    let end = start + usize::try_from(frame_count).unwrap() * channels;
    assert!(
        frames.len() >= end,
        "the decoder wrote {} frames, which is fewer than the {frame_count} frames after the {pre_skip} frame pre-skip",
        frames.len() / channels,
    );
    frames[start..end].to_vec()
}

/// Returns the root mean square of `frames`.
fn rms(frames: &[i16]) -> f64 {
    let sum: f64 = frames
        .iter()
        .map(|&sample| f64::from(sample) * f64::from(sample))
        .sum();
    (sum / frames.len() as f64).sqrt()
}

/// Returns the energy of `frames` from `low` up to `high` Hz: the sum of the
/// squared magnitudes of every frequency, in steps of 20 Hz.
fn band_energy(frames: &[i16], sample_rate: u32, low: f64, high: f64) -> f64 {
    let mut total = 0.0;
    let mut frequency = low;
    while frequency < high {
        let magnitude = tone_energy(frames, sample_rate, frequency);
        total += magnitude * magnitude;
        frequency += 20.0;
    }
    total
}

/// Returns the total length of `packets`, in bytes.
fn packet_bytes(packets: &[Vec<u8>]) -> usize {
    packets.iter().map(Vec::len).sum()
}

/// Encodes the mono fixture with `settings` and returns the length of every
/// packet, in bytes.
fn encoded_bytes(settings: OpusSettings) -> usize {
    let vfs = writable_vfs();
    let content = import(&vfs, "tone_mono_44100.wav").unwrap();

    let asset = OpusProcessor::new(settings)
        .process(Arc::new(content), &mut dependencies())
        .unwrap();

    let (_, _, _, packets) = opus(asset);
    packet_bytes(&packets)
}

#[test]
fn explicit_settings_encode_a_mono_source_into_opus_packets() {
    let vfs = writable_vfs();
    let content = import(&vfs, "tone_mono_44100.wav").unwrap();

    let asset = OpusProcessor::new(opus_settings())
        .process(Arc::new(content), &mut dependencies())
        .unwrap();

    let (channel_count, _, _, packets) = opus(asset);
    assert_eq!(channel_count, 1);
    assert!(!packets.is_empty(), "the asset holds no packets");
    for packet in &packets {
        assert!(!packet.is_empty(), "the asset holds an empty packet");
        assert!(
            packet.len() <= PACKET_LIMIT,
            "a packet of {} bytes exceeds the codec limit of {PACKET_LIMIT}",
            packet.len(),
        );
    }
}

#[test]
fn the_stored_frame_count_is_the_frame_count_after_resampling() {
    let vfs = writable_vfs();
    let content = import(&vfs, "tone_mono_44100.wav").unwrap();
    let source_frames = content.frame_count();

    let asset = OpusProcessor::new(opus_settings())
        .process(Arc::new(content), &mut dependencies())
        .unwrap();

    let (_, _, frame_count, _) = opus(asset);
    assert_eq!(source_frames, 22050);
    assert_eq!(
        frame_count, 24000,
        "the stored count is not the count at 48000 Hz"
    );
}

#[test]
fn the_stored_pre_skip_is_the_encoder_lookahead() {
    let vfs = writable_vfs();
    let content = import(&vfs, "tone_mono_44100.wav").unwrap();

    let asset = OpusProcessor::new(opus_settings())
        .process(Arc::new(content), &mut dependencies())
        .unwrap();

    let (_, pre_skip, _, _) = opus(asset);
    let mut encoder = Encoder::new(48000, Channels::Mono, Application::Audio).unwrap();
    let lookahead = u32::try_from(encoder.get_lookahead().unwrap()).unwrap();
    assert_eq!(
        pre_skip, lookahead,
        "the stored pre-skip is not the lookahead"
    );
}

#[test]
fn processing_the_same_content_twice_yields_identical_asset_bytes() {
    let vfs = writable_vfs();
    let content = import(&vfs, "tone_stereo_44100.wav").unwrap();

    let first = OpusProcessor::new(opus_settings())
        .process(Arc::new(content.clone()), &mut dependencies())
        .unwrap();
    let second = OpusProcessor::new(opus_settings())
        .process(Arc::new(content), &mut dependencies())
        .unwrap();

    assert_eq!(
        first.write_to_vec().unwrap(),
        second.write_to_vec().unwrap(),
        "the encoder is not deterministic"
    );
}

#[test]
fn decoding_yields_the_stored_frame_count_and_the_source_duration() {
    let vfs = writable_vfs();
    let content = import(&vfs, "tone_mono_44100.wav").unwrap();
    let source_seconds = content.frame_count() as f64 / f64::from(content.sample_rate());

    let asset = OpusProcessor::new(opus_settings())
        .process(Arc::new(content), &mut dependencies())
        .unwrap();

    let (channel_count, pre_skip, frame_count, packets) = opus(asset);
    let decoded = decoded_frames(&packets, channel_count);
    assert!(
        decoded.len() / usize::from(channel_count) >= usize::try_from(frame_count).unwrap(),
        "the decoder wrote {} frames, which is fewer than the stored {frame_count}",
        decoded.len() / usize::from(channel_count),
    );

    let run = trim(&decoded, channel_count, pre_skip, frame_count);
    let seconds = (run.len() / usize::from(channel_count)) as f64 / 48000.0;
    assert!(
        (seconds - source_seconds).abs() < 0.001,
        "the trimmed run lasts {seconds} s, not {source_seconds} s",
    );
}

#[test]
fn the_decoded_signal_matches_the_source() {
    let vfs = writable_vfs();
    let content = import(&vfs, "tone_mono_44100.wav").unwrap();
    let source = content.frames().to_vec();

    let asset = OpusProcessor::new(opus_settings())
        .process(Arc::new(content), &mut dependencies())
        .unwrap();

    let (channel_count, pre_skip, frame_count, packets) = opus(asset);
    let run = trim(
        &decoded_frames(&packets, channel_count),
        channel_count,
        pre_skip,
        frame_count,
    );

    let ratio = rms(&run) / rms(&source);
    assert!(
        (ratio - 1.0).abs() < 0.05,
        "the root mean square ratio is {ratio}",
    );

    let tone = tone_energy(&run, 48000, 440.0);
    let below = tone_energy(&run, 48000, 400.0);
    let above = tone_energy(&run, 48000, 480.0);
    assert!(tone > 4000.0, "the tone of the run is at {tone}");
    assert!(
        tone > 10.0 * below.max(above),
        "the tone at 440 Hz ({tone}) does not dominate its neighbours ({below}, {above})",
    );
}

#[test]
fn a_stereo_source_decodes_two_channels_whose_tones_differ() {
    let vfs = writable_vfs();
    let content = import(&vfs, "tone_stereo_44100.wav").unwrap();

    let asset = OpusProcessor::new(OpusSettings {
        channel: Channel::Source,
        ..opus_settings()
    })
    .process(Arc::new(content), &mut dependencies())
    .unwrap();

    let (channel_count, pre_skip, frame_count, packets) = opus(asset);
    assert_eq!(channel_count, 2);
    let run = trim(
        &decoded_frames(&packets, channel_count),
        channel_count,
        pre_skip,
        frame_count,
    );
    let left = channel(&run, 2, 0);
    let right = channel(&run, 2, 1);
    assert_ne!(left, right, "the two channels carry the same samples");

    let left_tone = tone_energy(&left, 48000, 440.0);
    let right_tone = tone_energy(&right, 48000, 880.0);
    assert!(
        left_tone > 2000.0,
        "the left channel lost its 440 Hz tone: {left_tone}"
    );
    assert!(
        right_tone > 2000.0,
        "the right channel lost its 880 Hz tone: {right_tone}"
    );
    assert!(
        left_tone > 10.0 * tone_energy(&left, 48000, 880.0),
        "the left channel carries the tone of the right channel",
    );
    assert!(
        right_tone > 10.0 * tone_energy(&right, 48000, 440.0),
        "the right channel carries the tone of the left channel",
    );
}

#[test]
fn folding_a_stereo_source_to_mono_decodes_both_tones() {
    let vfs = writable_vfs();
    let content = import(&vfs, "tone_stereo_44100.wav").unwrap();

    let asset = OpusProcessor::new(OpusSettings {
        channel: Channel::Mono,
        ..opus_settings()
    })
    .process(Arc::new(content), &mut dependencies())
    .unwrap();

    let (channel_count, pre_skip, frame_count, packets) = opus(asset);
    assert_eq!(channel_count, 1);
    let run = trim(
        &decoded_frames(&packets, channel_count),
        channel_count,
        pre_skip,
        frame_count,
    );

    let low = tone_energy(&run, 48000, 440.0);
    let high = tone_energy(&run, 48000, 880.0);
    assert!(
        low > 1000.0,
        "the folded channel dropped the 440 Hz tone: {low}"
    );
    assert!(
        high > 1000.0,
        "the folded channel dropped the 880 Hz tone: {high}"
    );
}

#[test]
fn an_8000_hz_rate_narrows_the_band_and_still_decodes_at_48000_hz() {
    let vfs = writable_vfs();
    let content = import(&vfs, "tone_mono_44100.wav").unwrap();
    let source_seconds = content.frame_count() as f64 / f64::from(content.sample_rate());

    let asset = OpusProcessor::new(OpusSettings {
        sample_rate: OpusSampleRate::Hz8000,
        ..opus_settings()
    })
    .process(Arc::new(content), &mut dependencies())
    .unwrap();

    let (channel_count, pre_skip, frame_count, packets) = opus(asset);
    assert_eq!(channel_count, 1);
    // The asset carries no rate, so the counts are in the frames a decoder
    // writes at 48000 Hz. The source lasts half a second, which is 24000 frames
    // at that rate, and the lookahead of 8000 Hz is scaled by 48000 / 8000.
    let mut encoder = Encoder::new(8000, Channels::Mono, Application::Audio).unwrap();
    let lookahead = u32::try_from(encoder.get_lookahead().unwrap()).unwrap();
    let expected_pre_skip = lookahead * (48000 / 8000);
    assert_ne!(
        expected_pre_skip, lookahead,
        "the pre-skip at 48000 Hz is the plain lookahead, so the test cannot see the scale",
    );
    assert_eq!(
        pre_skip, expected_pre_skip,
        "the pre-skip is not the lookahead of the encoder at 48000 Hz",
    );
    assert_eq!(
        frame_count, 24_000,
        "the frame count is not the half second the source lasts",
    );
    let run = trim(
        &decoded_frames(&packets, channel_count),
        channel_count,
        pre_skip,
        frame_count,
    );
    let seconds = (run.len() / usize::from(channel_count)) as f64 / 48000.0;
    assert!(
        (seconds - source_seconds).abs() < 0.001,
        "the trimmed run lasts {seconds} s, not {source_seconds} s",
    );

    // The decoder writes 48000 Hz. A tone that landed at another frequency would
    // mean the rate changed the playback speed instead of the band.
    let tone = tone_energy(&run, 48000, 440.0);
    assert!(tone > 4000.0, "the run lost its 440 Hz tone: {tone}");
    assert!(
        tone > 10.0 * tone_energy(&run, 48000, 880.0),
        "the tone of the run is not at 440 Hz",
    );

    let below = band_energy(&run, 48000, 100.0, 4000.0);
    let above = band_energy(&run, 48000, 4000.0, 20000.0);
    assert!(
        above < below * 0.01,
        "the energy above 4 kHz ({above}) is not small beside the energy below it ({below})",
    );
}

#[test]
fn audio_quality_0_produces_fewer_bytes_than_audio_quality_10() {
    let low = encoded_bytes(OpusSettings {
        audio_quality: AudioQuality::Quality0,
        ..opus_settings()
    });
    let high = encoded_bytes(OpusSettings {
        audio_quality: AudioQuality::Quality10,
        ..opus_settings()
    });

    assert!(
        low < high,
        "quality 0 spent {low} bytes and quality 10 spent {high}"
    );
}

#[test]
fn a_low_bitrate_produces_fewer_bytes_than_a_high_bitrate() {
    let low = encoded_bytes(OpusSettings {
        bitrate: Bitrate::Kbit16,
        ..opus_settings()
    });
    let middle = encoded_bytes(OpusSettings {
        bitrate: Bitrate::Kbit96,
        ..opus_settings()
    });
    let high = encoded_bytes(OpusSettings {
        bitrate: Bitrate::Kbit256,
        ..opus_settings()
    });

    assert!(
        low < middle,
        "16 kbit/s spent {low} bytes and 96 kbit/s spent {middle}"
    );
    assert!(
        middle < high,
        "96 kbit/s spent {middle} bytes and 256 kbit/s spent {high}"
    );
}

#[test]
fn a_burst_decodes_to_a_run_that_starts_with_the_burst_and_ends_in_near_silence() {
    let vfs = writable_vfs();
    let content = import(&vfs, "burst_mono_48000.wav").unwrap();
    let source_frames = content.frame_count();

    let asset = OpusProcessor::new(opus_settings())
        .process(Arc::new(content), &mut dependencies())
        .unwrap();

    let (channel_count, pre_skip, frame_count, packets) = opus(asset);
    assert_eq!(
        usize::try_from(frame_count).unwrap(),
        source_frames,
        "the stored frame count is not the frame count of the source",
    );
    let run = trim(
        &decoded_frames(&packets, channel_count),
        channel_count,
        pre_skip,
        frame_count,
    );

    // The burst lasts 5 ms, which is 240 frames at 48000 Hz. The encoder smears
    // its release over the frames that follow it, so the rest of the run keeps a
    // small residue instead of exact silence.
    let channels = usize::from(channel_count);
    let burst = rms(&run[..240 * channels]);
    let rest = rms(&run[240 * channels..]);
    assert!(
        burst > 1000.0,
        "the run starts with silence: the first 240 frames are at {burst}",
    );
    assert!(
        rest * 20.0 < burst,
        "the burst leaks into the rest of the run: the burst is at {burst} and the rest at {rest}",
    );
}

#[test]
fn a_silent_source_decodes_to_a_run_of_the_source_length_with_no_energy() {
    let vfs = writable_vfs();
    let content = import(&vfs, "silence_mono_44100.wav").unwrap();
    let source_seconds = content.frame_count() as f64 / f64::from(content.sample_rate());

    let asset = OpusProcessor::new(opus_settings())
        .process(Arc::new(content), &mut dependencies())
        .unwrap();

    let (channel_count, pre_skip, frame_count, packets) = opus(asset);
    let run = trim(
        &decoded_frames(&packets, channel_count),
        channel_count,
        pre_skip,
        frame_count,
    );

    let seconds = (run.len() / usize::from(channel_count)) as f64 / 48000.0;
    assert!(
        (seconds - source_seconds).abs() < 0.001,
        "the trimmed run lasts {seconds} s, not {source_seconds} s",
    );
    let peak = run
        .iter()
        .map(|sample| sample.unsigned_abs())
        .max()
        .unwrap();
    assert_eq!(peak, 0, "the run carries energy: the peak is {peak}");
}

#[test]
fn opus_content_with_no_frames_reports_empty() {
    let content = AudioContent::new(44100, 1, Vec::new());

    let error = OpusProcessor::new(opus_settings())
        .process(Arc::new(content), &mut dependencies())
        .unwrap_err();

    assert!(matches!(error, AssetProcessingError::Empty), "{error:?}");
}
