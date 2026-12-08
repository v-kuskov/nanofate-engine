use std::{num::NonZeroUsize, path::PathBuf, sync::Arc};

use assets::AudioAsset;
use assets_pipeline::{
    AssetImportError, AssetProcessingError,
    content::{AudioContent, AudioImporter, ContentImporter},
    processor::{Channel, ContentProcessor, PcmProcessor},
};
use async_pool::Executor;
use bytes::Bytes;
use vfs::{MemorySource, Mount, MountPoint, Vfs, VfsPath};

fn writable_vfs() -> (Vfs, Executor) {
    let source = Arc::new(MemorySource::new());
    let mut builder = Vfs::builder(Executor::new(NonZeroUsize::new(2).unwrap()));
    builder
        .mount(Mount {
            point: MountPoint::new("/").unwrap(),
            source,
            priority: 0,
            writable: true,
        })
        .unwrap();
    (
        builder.build(),
        Executor::new(NonZeroUsize::new(1).unwrap()),
    )
}

fn save(vfs: &Vfs, io: &Executor, path: &str, data: Vec<u8>) -> VfsPath {
    let path = VfsPath::new(path).unwrap();
    io.block_on(vfs.save(&path, Bytes::from(data))).unwrap();
    path
}

fn fixture(name: &str) -> Vec<u8> {
    let path = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .join("data/sound")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
}

fn import(vfs: &Vfs, io: &Executor, name: &str) -> Result<AudioContent, AssetImportError> {
    let path = save(vfs, io, &format!("/sound/{name}"), fixture(name));
    AudioImporter::new(vfs).import(&path)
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
    let (vfs, io) = writable_vfs();

    let content = import(&vfs, &io, "tone_mono_44100.wav").unwrap();

    assert_eq!(content.sample_rate(), 44100);
    assert_eq!(content.channel_count(), 1);
    assert_eq!(content.frame_count(), 22050);
    assert_eq!(content.frames().len(), 22050);
}

#[test]
fn a_flac_imports_the_samples_of_its_wav_twin() {
    let (vfs, io) = writable_vfs();

    let wav = import(&vfs, &io, "tone_mono_44100.wav").unwrap();
    let flac = import(&vfs, &io, "tone_mono_44100.flac").unwrap();

    assert_eq!(
        flac, wav,
        "the lossless source does not import to the samples of its twin"
    );
}

#[test]
fn a_stereo_source_imports_two_channels_whose_samples_differ() {
    let (vfs, io) = writable_vfs();

    let content = import(&vfs, &io, "tone_stereo_44100.wav").unwrap();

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
    let (vfs, io) = writable_vfs();

    let content = import(&vfs, &io, "tone_mono_44100_24bit.wav").unwrap();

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
fn a_source_the_vfs_cannot_read_reports_the_vfs_error() {
    let (vfs, _io) = writable_vfs();
    let path = VfsPath::new("/sound/missing.wav").unwrap();

    let error = AudioImporter::new(&vfs).import(&path).unwrap_err();

    assert!(matches!(error, AssetImportError::Vfs(_)));
}

#[test]
fn a_source_that_is_not_audio_reports_unreadable() {
    let (vfs, io) = writable_vfs();
    let path = save(&vfs, &io, "/sound/notes.txt", b"this is not audio".to_vec());

    let error = AudioImporter::new(&vfs).import(&path).unwrap_err();

    assert!(matches!(error, AssetImportError::Unreadable));
}

#[test]
fn a_truncated_source_reports_unreadable() {
    let (vfs, io) = writable_vfs();
    let source = fixture("tone_mono_44100.wav");
    let path = save(&vfs, &io, "/sound/truncated.wav", source[..100].to_vec());

    let error = AudioImporter::new(&vfs).import(&path).unwrap_err();

    assert!(matches!(error, AssetImportError::Unreadable));
}

#[test]
fn a_source_holding_no_frames_reports_unreadable() {
    let (vfs, io) = writable_vfs();
    let path = save(&vfs, &io, "/sound/empty.wav", wav_with_no_frames());

    let error = AudioImporter::new(&vfs).import(&path).unwrap_err();

    assert!(matches!(error, AssetImportError::Unreadable));
}

#[test]
fn importing_one_fixture_twice_produces_equal_content() {
    let (vfs, io) = writable_vfs();

    let first = import(&vfs, &io, "tone_stereo_44100.wav").unwrap();
    let second = import(&vfs, &io, "tone_stereo_44100.wav").unwrap();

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
fn default_settings_resample_a_mono_source_to_48000_hz() {
    let (vfs, io) = writable_vfs();
    let content = import(&vfs, &io, "tone_mono_44100.wav").unwrap();
    let predicted = (content.frame_count() as f64 * 48000.0 / 44100.0).round() as usize;

    let asset = PcmProcessor::new().process(content).unwrap();

    let (sample_rate, channel_count, frames) = pcm(asset);
    assert_eq!(sample_rate, 48000);
    assert_eq!(channel_count, 1);
    assert_eq!(frames.len(), predicted, "the frame count is not the ratio");
    assert_eq!(frames.len(), 24000);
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
    let (vfs, io) = writable_vfs();
    let content = import(&vfs, &io, "tone_stereo_44100.wav").unwrap();

    let asset = PcmProcessor::new()
        .with_sample_rate(44100)
        .with_channel(Channel::Source)
        .process(content)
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
    let (vfs, io) = writable_vfs();
    let content = import(&vfs, &io, "tone_stereo_44100.wav").unwrap();
    let left = channel(content.frames(), 2, 0);
    let right = channel(content.frames(), 2, 1);

    let asset = PcmProcessor::new()
        .with_sample_rate(44100)
        .with_channel(Channel::Mono)
        .process(content)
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
    let (vfs, io) = writable_vfs();
    let content = import(&vfs, &io, "tone_mono_44100.wav").unwrap();

    let asset = PcmProcessor::new()
        .with_sample_rate(22050)
        .process(content)
        .unwrap();

    let (sample_rate, channel_count, frames) = pcm(asset);
    assert_eq!(sample_rate, 22050);
    assert_eq!(channel_count, 1);
    assert_eq!(frames.len(), 11025);
}

#[test]
fn a_source_at_the_target_rate_keeps_its_frames() {
    let (vfs, io) = writable_vfs();
    let content = import(&vfs, &io, "tone_stereo_48000.flac").unwrap();
    let source = content.frames().to_vec();

    let asset = PcmProcessor::new()
        .with_sample_rate(48000)
        .with_channel(Channel::Source)
        .process(content)
        .unwrap();

    let (sample_rate, channel_count, frames) = pcm(asset);
    assert_eq!(sample_rate, 48000);
    assert_eq!(channel_count, 2);
    assert_eq!(frames, source, "the matching rate was resampled anyway");
}

#[test]
fn resampling_keeps_the_source_start_and_the_source_tail() {
    let (vfs, io) = writable_vfs();
    let content = import(&vfs, &io, "tone_mono_44100.wav").unwrap();
    let source = content.frames().to_vec();

    let asset = PcmProcessor::new().process(content).unwrap();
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
fn content_with_no_frames_reports_empty() {
    let content = AudioContent::new(44100, 1, Vec::new());

    let error = PcmProcessor::new().process(content).unwrap_err();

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
