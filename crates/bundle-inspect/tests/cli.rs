// SPDX-License-Identifier: GPL-3.0-or-later

//! The bundle-inspect program: the table that it prints for the Bundles that it
//! is given.

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use assets::file::{BundleLayout, CookedAssetData, FORMAT_VERSION, TRAILER_LEN};
use assets::{Asset, AssetId, ImageAsset, ImageAssetFormat, ShaderAsset, ShaderAssetType};
use speedy::Writable;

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

    /// Writes `bytes` into the file `name` of the directory and gives the path
    /// of the file.
    fn bundle(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.path.join(name);
        fs::write(&path, bytes).expect("the Bundle is written");
        path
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

/// The payload of `asset`, which the writer stores the way its type chooses.
fn data<A: Asset>(asset: &A) -> CookedAssetData {
    CookedAssetData::new(asset).expect("the asset packs into a payload")
}

/// The payload of `asset`, which the name table reaches by `name`.
fn named_data<A: Asset>(name: &str, asset: &A) -> CookedAssetData {
    CookedAssetData::named(name, asset).expect("the asset packs into a payload")
}

/// The bytes of the Bundle that holds `parts`.
fn bundle<const N: usize>(data: [(AssetId, CookedAssetData); N]) -> Vec<u8> {
    BundleLayout::new(data)
        .expect("the parts form the layout of a Bundle")
        .write()
}

/// Runs the program on `paths` and gives what it printed.
fn run(paths: &[&Path]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_bundle-inspect"))
        .args(paths)
        .output()
        .expect("the program runs")
}

/// The text that the program printed on its standard output.
fn printed(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("the program prints text")
}

/// The text that the program printed on its standard error.
fn reported_error(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("the program prints text")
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
fn prints_the_table_of_the_bundle_that_it_is_given() {
    let scratch = Scratch::new("one-bundle");
    let named = shader(0x2a);
    let compressed = image();
    let named_len = named.write_to_vec().expect("the asset serializes").len() as u64;
    let compressed_len = compressed
        .write_to_vec()
        .expect("the asset serializes")
        .len() as u64;
    let bytes = bundle([
        (id("hero"), named_data("hero", &named)),
        (id("skin"), data(&compressed)),
    ]);
    let path = scratch.bundle("hero.asset", &bytes);

    let output = run(&[&path]);
    assert!(output.status.success(), "{}", reported_error(&output));
    let text = printed(&output);

    let head = line(&text, "hero.asset");
    assert!(
        head.contains(&format!("format {FORMAT_VERSION}")),
        "the table names the format version: {head}"
    );
    assert!(
        head.contains("members 2"),
        "the table names the member count: {head}"
    );
    assert!(
        head.contains(&format!("file {}", bytes.len())),
        "the table names the bytes that the file holds: {head}"
    );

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

    let total = line(&text, "total");
    assert!(
        total.contains("bundles 1"),
        "the total counts the one Bundle that it was given: {total}"
    );
    assert!(
        total.contains(&format!("file {}", bytes.len())),
        "the total holds the {} bytes of the file: {total}",
        bytes.len()
    );
    assert!(
        total.contains(&format!("stored {}", named_len + stored)),
        "the total adds up the stored size of every Member: {total}"
    );
    assert!(
        total.contains(&format!("uncompressed {}", named_len + compressed_len)),
        "the total adds up the uncompressed size of every Member: {total}"
    );
}

#[test]
fn reports_every_bundle_that_it_is_given() {
    let scratch = Scratch::new("several-bundles");
    let hero = scratch.bundle(
        "hero.asset",
        &bundle([(id("hero"), named_data("hero", &shader(0x01)))]),
    );
    let boss = scratch.bundle("boss.asset", &bundle([(id("boss"), data(&shader(0x02)))]));

    let output = run(&[&hero, &boss]);
    assert!(output.status.success(), "{}", reported_error(&output));
    let text = printed(&output);

    assert!(
        line(&text, "hero.asset").contains("members 1"),
        "the first Bundle reaches a table of its own:\n{text}"
    );
    assert!(
        line(&text, "boss.asset").contains("members 1"),
        "the second Bundle reaches a table of its own:\n{text}"
    );

    let on_disk: u64 = [&hero, &boss]
        .iter()
        .map(|path| fs::metadata(path).expect("the Bundle is on disk").len())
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
fn refuses_a_path_that_is_not_a_file_and_still_reports_the_rest() {
    let scratch = Scratch::new("directory");
    let folder = scratch.path().join("folder");
    fs::create_dir_all(&folder).expect("the directory is created");
    let hero = scratch.bundle(
        "hero.asset",
        &bundle([(id("hero"), named_data("hero", &shader(0x01)))]),
    );

    let output = run(&[&folder, &hero]);
    assert!(
        !output.status.success(),
        "a path that is not a file is a failure:\n{}",
        printed(&output)
    );
    let text = printed(&output);

    let refusal = line(&text, "folder");
    assert!(
        refusal.contains("is not a file"),
        "the refusal names the reason and the path: {refusal}"
    );
    assert!(
        line(&text, "hero.asset").contains("members 1"),
        "the Bundle that follows the directory is still reported:\n{text}"
    );
    assert!(
        line(&text, "total").contains("bundles 1"),
        "a path that is not a file is no Bundle:\n{text}"
    );
}

#[test]
fn refuses_a_path_that_does_not_exist() {
    let scratch = Scratch::new("missing-path");
    let missing = scratch.path().join("ghost.asset");
    let hero = scratch.bundle(
        "hero.asset",
        &bundle([(id("hero"), named_data("hero", &shader(0x01)))]),
    );

    let output = run(&[&missing, &hero]);
    assert!(
        !output.status.success(),
        "a path that holds no file is a failure:\n{}",
        printed(&output)
    );
    let text = printed(&output);

    let refusal = line(&text, "ghost.asset");
    assert!(
        refusal.contains("does not read"),
        "the refusal names the reason and the path: {refusal}"
    );
    assert!(
        line(&text, "hero.asset").contains("members 1"),
        "the Bundle that follows the missing path is still reported:\n{text}"
    );
}

#[test]
fn a_bundle_whose_payload_is_corrupt_is_still_reported() {
    let scratch = Scratch::new("corrupt-payload");
    let mut bytes = bundle([(id("skin"), data(&image()))]);
    bytes[..4].fill(0);
    let path = scratch.bundle("skin.asset", &bytes);

    let output = run(&[&path]);
    assert!(output.status.success(), "{}", reported_error(&output));
    let text = printed(&output);

    let cells = row(&text, id("skin"));
    assert_eq!(
        cells[4], "zstd",
        "inspection reads the tables and not the payload:\n{text}"
    );
    assert_eq!(cells[2], ImageAsset::TYPE.to_string());
}

#[test]
fn a_bundle_that_the_reader_refuses_is_reported_and_does_not_stop_the_rest() {
    // A Bundle whose Root Asset name repeats another's was the example that this
    // test once wrote, and no file can hold it: the layout refuses two parts of
    // one name before the writer runs. A corrupted magic stands in for it,
    // because a file that the writer produces opens.
    let scratch = Scratch::new("refused-bundle");
    let mut refused = bundle([(id("hero"), named_data("hero", &shader(0x01)))]);
    let magic = refused.len() - TRAILER_LEN;
    refused[magic] ^= 0xff;
    let broken = scratch.bundle("broken.asset", &refused);
    let hero = scratch.bundle(
        "hero.asset",
        &bundle([(id("hero"), named_data("hero", &shader(0x01)))]),
    );

    let output = run(&[&broken, &hero]);
    assert!(
        !output.status.success(),
        "a Bundle that the reader refuses is a failure:\n{}",
        printed(&output)
    );
    let text = printed(&output);

    let refusal = line(&text, "broken.asset");
    assert!(
        refusal.contains("does not open"),
        "the output says why the Bundle is not read: {refusal}"
    );
    assert!(
        line(&text, "hero.asset").contains("members 1"),
        "the Bundle that follows the refused one is still reported:\n{text}"
    );

    let on_disk: u64 = [&broken, &hero]
        .iter()
        .map(|path| fs::metadata(path).expect("the Bundle is on disk").len())
        .sum();
    let total = line(&text, "total");
    assert!(
        total.contains("bundles 2"),
        "the total counts the Bundle that does not open: {total}"
    );
    assert!(
        total.contains(&format!("file {on_disk}")),
        "the total holds the bytes of the Bundle that does not open: {total}"
    );
}

#[test]
fn a_run_without_a_path_is_a_usage_error() {
    let output = run(&[]);

    assert!(
        !output.status.success(),
        "the program needs at least one path:\n{}",
        printed(&output)
    );
    assert!(
        reported_error(&output).contains("Usage"),
        "the program prints how it is used: {}",
        reported_error(&output)
    );
}
