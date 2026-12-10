//! The bundle-inspect program: the table that it prints for a directory of
//! Bundles.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use assets::file::{BundleLayout, FORMAT_VERSION, Part, TRAILER_LEN};
use assets::{Asset, AssetId, ImageAsset, ImageAssetFormat, ShaderAsset, ShaderAssetType};
use speedy::Writable;
fn bundle(parts: Vec<(AssetId, Part)>) -> Vec<u8> {
    BundleLayout::new(parts).unwrap().write()
}

fn part<A: Asset>(asset: &A) -> Part {
    Part::new(asset).unwrap()
}

fn named_part<A: Asset>(name: &str, asset: &A) -> Part {
    Part::named(name, asset).unwrap()
}
/// A directory that the test writes its Bundles into, and removes when it ends.
struct Scratch {
    path: PathBuf,
}

impl Scratch {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("bundle-inspect-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("the scratch directory is created");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// The Asset Id that the test names by the text.
fn id(text: &str) -> AssetId {
    AssetId::of(&[text.as_bytes()])
}

fn shader(byte: u8) -> ShaderAsset {
    ShaderAsset {
        stage: ShaderAssetType::Compute,
        bytecode: vec![byte, 0x03, 0x07, 0x00],
    }
}

/// An Image Asset, which the writer stores as one zstd frame.
fn image() -> ImageAsset {
    ImageAsset::new(ImageAssetFormat::Rgba8Unorm, 1, 8, 8, vec![0x11; 8 * 8 * 4])
}

/// Runs the program on `dir` and gives what it printed.
fn run(dir: &Path) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_bundle-inspect"))
        .arg(dir)
        .output()
        .expect("the program runs");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    String::from_utf8(output.stdout).expect("the program prints text")
}

/// The line of `text` that holds `needle`.
fn line<'a>(text: &'a str, needle: &str) -> &'a str {
    text.lines()
        .find(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("the output holds a line with {needle}:\n{text}"))
}

/// The cells of the member row that the Asset Id `id` marks.
fn row(text: &str, id: AssetId) -> Vec<String> {
    line(text, &id.to_string())
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

#[test]
fn prints_a_table_for_every_bundle_and_a_total_that_matches_the_bytes_on_disk() {
    let dir = Scratch::new("every-bundle");
    fs::write(
        dir.path().join("hero.asset"),
        bundle(vec![(id("hero"), named_part("hero", &shader(0x01)))]),
    )
    .unwrap();
    fs::write(
        dir.path().join("boss.asset"),
        bundle(vec![(id("boss"), part(&shader(0x02)))]),
    )
    .unwrap();
    fs::write(dir.path().join("notes.txt"), b"not a Bundle").unwrap();

    let text = run(dir.path());

    let hero = line(&text, "hero.asset");
    assert!(
        hero.contains(&format!("format {FORMAT_VERSION}")),
        "the table names the format version: {hero}"
    );
    assert!(
        hero.contains("members 1"),
        "the table names the member count: {hero}"
    );
    assert!(
        line(&text, "boss.asset").contains("members 1"),
        "every Bundle reaches a table of its own:\n{text}"
    );
    assert!(
        !text.contains("notes.txt"),
        "a file that is not a Bundle reaches no table:\n{text}"
    );

    let on_disk: u64 = ["hero.asset", "boss.asset"]
        .iter()
        .map(|name| fs::metadata(dir.path().join(name)).unwrap().len())
        .sum();
    let total = line(&text, "total");
    assert!(
        total.contains("bundles 2"),
        "the total counts both Bundles: {total}"
    );
    assert!(
        total.contains(&format!("file {on_disk}")),
        "the total holds the {on_disk} bytes that the two files occupy: {total}"
    );
}

#[test]
fn a_named_and_a_compressed_member_show_their_name_their_storage_and_both_sizes() {
    let dir = Scratch::new("named-and-compressed");
    let named = shader(0x2a);
    let compressed = image();
    let named_len = named.write_to_vec().unwrap().len() as u64;
    let compressed_len = compressed.write_to_vec().unwrap().len() as u64;
    fs::write(
        dir.path().join("hero.asset"),
        bundle(vec![
            (id("hero"), named_part("hero", &named)),
            (id("skin"), part(&compressed)),
        ]),
    )
    .unwrap();

    let text = run(dir.path());

    assert_eq!(
        row(&text, id("hero")),
        [
            "hero".to_owned(),
            id("hero").to_string(),
            ShaderAsset::TYPE.to_string(),
            ShaderAsset::VERSION.to_string(),
            "stored".to_owned(),
            named_len.to_string(),
            named_len.to_string(),
        ],
        "the named Member carries its name, its storage and both sizes"
    );

    let cells = row(&text, id("skin"));
    assert_eq!(cells[0], "-", "a Member that no name reaches holds no name");
    assert_eq!(cells[1], id("skin").to_string());
    assert_eq!(cells[2], ImageAsset::TYPE.to_string());
    assert_eq!(cells[3], ImageAsset::VERSION.to_string());
    assert_eq!(cells[4], "zstd");
    assert_eq!(
        cells[6],
        compressed_len.to_string(),
        "the uncompressed size is the size that the payload holds before its storage"
    );
    let stored: u64 = cells[5].parse().expect("the stored size is a number");
    assert!(
        stored < compressed_len,
        "the stored size is the frame that the file holds, and the writer compressed it"
    );
}

#[test]
fn a_bundle_whose_payload_is_corrupt_is_still_reported() {
    let dir = Scratch::new("corrupt-payload");
    let mut bytes = bundle(vec![(id("skin"), part(&image()))]);
    bytes[..4].fill(0);
    fs::write(dir.path().join("skin.asset"), &bytes).unwrap();

    let text = run(dir.path());

    let cells = row(&text, id("skin"));
    assert_eq!(
        cells[4], "zstd",
        "inspection reads the tables and not the payload:\n{text}"
    );
    assert_eq!(cells[2], ImageAsset::TYPE.to_string());
}

#[test]
fn a_bundle_that_the_reader_refuses_is_reported_and_does_not_stop_the_run() {
    let dir = Scratch::new("refused-bundle");
    let mut refused = bundle(vec![(id("hero"), named_part("hero", &shader(0x01)))]);
    let magic = refused.len() - TRAILER_LEN;
    refused[magic] ^= 0xff;
    fs::write(dir.path().join("broken.asset"), &refused).unwrap();
    fs::write(
        dir.path().join("hero.asset"),
        bundle(vec![(id("hero"), named_part("hero", &shader(0x01)))]),
    )
    .unwrap();

    let text = run(dir.path());

    let broken = line(&text, "broken.asset");
    assert!(
        broken.contains("does not open"),
        "the output says why the Bundle is not read: {broken}"
    );
    assert!(
        line(&text, "hero.asset").contains("members 1"),
        "the other Bundle is still reported:\n{text}"
    );
    assert!(
        line(&text, "total").contains("bundles 2"),
        "the total counts the Bundle that does not open:\n{text}"
    );
}
