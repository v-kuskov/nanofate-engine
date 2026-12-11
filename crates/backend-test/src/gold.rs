// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    fs::{self, File},
    io::BufReader,
    path::{Path, PathBuf},
};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// Asserts that `rgba` is the gold Image `name`, within `tolerance` per channel.
///
/// The gold Image is `data/gold/<name>.png`. A mismatch writes the rendered bytes to
/// `.scratch/backend-test/<name>.actual.png` and panics with the number of differing pixels, the
/// largest channel difference, and the first three differing pixels.
pub fn assert_matches_gold(name: &str, width: u32, height: u32, rgba: &[u8], tolerance: u8) {
    assert_eq!(
        rgba.len(),
        width as usize * height as usize * 4,
        "{name}: the rendered Image holds {width}x{height} RGBA8 texels"
    );
    let path = gold_path(name);
    let gold = decode(&path);
    assert_eq!(
        (gold.width, gold.height),
        (width, height),
        "{name}: the gold Image {} is {}x{} but the render is {width}x{height}",
        path.display(),
        gold.width,
        gold.height
    );
    let mut differing = 0usize;
    let mut largest = 0u8;
    let mut first = Vec::new();
    for (index, (rendered, expected)) in rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(gold.rgba.as_chunks::<4>().0)
        .enumerate()
    {
        let difference = (0..4)
            .map(|channel| rendered[channel].abs_diff(expected[channel]))
            .max()
            .unwrap_or(0);
        if difference <= tolerance {
            continue;
        }
        differing += 1;
        largest = largest.max(difference);
        if first.len() < 3 {
            first.push((
                (index as u32) % width,
                (index as u32) / width,
                [rendered[0], rendered[1], rendered[2], rendered[3]],
                [expected[0], expected[1], expected[2], expected[3]],
            ));
        }
    }
    if differing == 0 {
        return;
    }
    let actual = actual_path(name);
    write_png(&actual, width, height, rgba);
    panic!(
        "{name}: {differing} of {} pixels differ from the gold Image {} (tolerance {tolerance}, \
         largest channel difference {largest}); the first differences at (x, y, rendered, \
         expected) are {first:?}; the rendered Image is written to {}",
        width as usize * height as usize,
        path.display(),
        actual.display()
    );
}

fn gold_path(name: &str) -> PathBuf {
    Path::new(ROOT)
        .join("data/gold")
        .join(format!("{name}.png"))
}

fn actual_path(name: &str) -> PathBuf {
    Path::new(ROOT)
        .join(".scratch/backend-test")
        .join(format!("{name}.actual.png"))
}

struct Gold {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

fn decode(path: &Path) -> Gold {
    let file = File::open(path)
        .unwrap_or_else(|error| panic!("the gold Image {} opens: {error}", path.display()));
    let mut reader = png::Decoder::new(BufReader::new(file))
        .read_info()
        .unwrap_or_else(|error| panic!("the gold Image {} is a PNG: {error}", path.display()));
    let mut buffer = vec![
        0;
        reader
            .output_buffer_size()
            .expect("the gold Image has a known size")
    ];
    let info = reader
        .next_frame(&mut buffer)
        .unwrap_or_else(|error| panic!("the gold Image {} decodes: {error}", path.display()));
    Gold {
        width: info.width,
        height: info.height,
        rgba: expand(
            info.color_type,
            info.bit_depth,
            &buffer[..info.buffer_size()],
        ),
    }
}

fn expand(color: png::ColorType, depth: png::BitDepth, data: &[u8]) -> Vec<u8> {
    assert_eq!(
        depth,
        png::BitDepth::Eight,
        "gold Images are 8 bits per channel"
    );
    match color {
        png::ColorType::Rgba => data.to_vec(),
        png::ColorType::Rgb => data
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|pixel| [pixel[0], pixel[1], pixel[2], 255])
            .collect(),
        png::ColorType::Grayscale => data
            .iter()
            .flat_map(|&value| [value, value, value, 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => data
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|pixel| [pixel[0], pixel[0], pixel[0], pixel[1]])
            .collect(),
        png::ColorType::Indexed => panic!("gold Images are not indexed"),
    }
}

fn write_png(path: &Path, width: u32, height: u32, rgba: &[u8]) {
    let directory = path.parent().expect("the actual Image has a directory");
    fs::create_dir_all(directory)
        .unwrap_or_else(|error| panic!("{} is created: {error}", directory.display()));
    let file = File::create(path)
        .unwrap_or_else(|error| panic!("the actual Image {} opens: {error}", path.display()));
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .expect("the actual Image header is written")
        .write_image_data(rgba)
        .expect("the actual Image data is written");
}
