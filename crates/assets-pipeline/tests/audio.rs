use std::{num::NonZeroUsize, path::PathBuf, sync::Arc};

use assets_pipeline::{
    AssetImportError,
    content::{AudioContent, AudioImporter, ContentImporter},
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
