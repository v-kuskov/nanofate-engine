use assets::{Asset, AudioAsset};
use speedy::{Readable, Writable};

fn round_trip(asset: AudioAsset) -> AudioAsset {
    let payload = asset.write_to_vec().unwrap();
    AudioAsset::read_from_buffer_copying_data(&payload).unwrap()
}

#[test]
fn pcm_round_trip_preserves_sample_rate_channel_count_and_frames() {
    let loaded = round_trip(AudioAsset::Pcm {
        sample_rate: 44100,
        channel_count: 2,
        frames: vec![0, -1, 32767, -32768, 7, -7],
    });

    let AudioAsset::Pcm {
        sample_rate,
        channel_count,
        frames,
    } = loaded
    else {
        panic!("the asset changed its variant");
    };
    assert_eq!(sample_rate, 44100);
    assert_eq!(channel_count, 2);
    assert_eq!(frames, vec![0, -1, 32767, -32768, 7, -7]);
}

#[test]
fn opus_round_trip_preserves_channel_count_pre_skip_frame_count_and_packets() {
    let loaded = round_trip(AudioAsset::Opus {
        channel_count: 1,
        pre_skip: 312,
        frame_count: 24000,
        packets: vec![vec![0xfc, 0xff, 0xfe], vec![], vec![1, 2, 3, 4]],
    });

    let AudioAsset::Opus {
        channel_count,
        pre_skip,
        frame_count,
        packets,
    } = loaded
    else {
        panic!("the asset changed its variant");
    };
    assert_eq!(channel_count, 1);
    assert_eq!(pre_skip, 312);
    assert_eq!(frame_count, 24000);
    assert_eq!(
        packets,
        vec![vec![0xfc, 0xff, 0xfe], vec![], vec![1, 2, 3, 4]]
    );
}

#[test]
fn type_identifier_and_version() {
    assert_eq!(AudioAsset::EXTENSION, "audio");
    assert_eq!(
        AudioAsset::TYPE.to_string(),
        "36badb96-d455-42da-bc5a-0ba846db4f1a"
    );
    assert_eq!(AudioAsset::VERSION, 1);
}
