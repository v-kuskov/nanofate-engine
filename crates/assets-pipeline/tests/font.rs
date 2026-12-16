// SPDX-License-Identifier: GPL-3.0-or-later

use std::{collections::BTreeMap, ops::Deref, path::PathBuf, sync::Arc};

use assets::{AssetId, AssetRef, FontAsset, Glyph, ImageAsset, file::AssetFile};
use assets_pipeline::{
    AssetImportError, AssetProcessingError,
    content::{ContentImporter, FontContent, FontImporter, Reads},
    cook::{AssetCooker, CookError, CookFailuresError, CookMode, CookOutcome},
    dependency::DependencyContext,
    processor::{ContentProcessor, FontProcessor, FontSettings, FontSize, ProcessorRegistry},
    script,
    validation::{Freshness, Validator},
};
use backend::vk;
use parking_lot::{Mutex, Once};
use vfs::{DirSource, Mount, MountPoint, Vfs, VfsPath};

/// A VFS whose root is a temporary physical project directory.
struct TestProject {
    _directory: tempfile::TempDir,
    vfs: Arc<Vfs>,
}

impl Deref for TestProject {
    type Target = Arc<Vfs>;

    fn deref(&self) -> &Self::Target {
        &self.vfs
    }
}

impl TestProject {
    /// Returns a VFS over the directory and the temporary directory that backs it.
    fn new(directory: tempfile::TempDir) -> Self {
        let vfs = directory_vfs(&directory);
        Self {
            _directory: directory,
            vfs,
        }
    }
}

fn writable_vfs() -> TestProject {
    TestProject::new(tempfile::tempdir().expect("the directory holds"))
}

/// A VFS whose root is the physical directory of the temporary directory.
fn directory_vfs(directory: &tempfile::TempDir) -> Arc<Vfs> {
    let source = DirSource::writable(directory.path()).expect("the directory opens");
    let mut builder =
        Vfs::builder("assets-pipeline-tests", "assets-pipeline").expect("the builder holds");
    builder.mount(Mount {
        point: MountPoint::new("/").expect("the mount point holds"),
        sources: vec![Arc::new(source)],
    });
    Arc::new(builder.build())
}

fn save(vfs: &Vfs, path: &str, data: &[u8]) -> VfsPath {
    let path = VfsPath::new(path).unwrap();
    vfs.save(&path, data).unwrap();
    path
}

/// Reads a bundled font file from data/fonts.
fn font_file(name: &str) -> Vec<u8> {
    let path = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .join("data/fonts")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
}

/// Reads the bundled OpenSans font file.
fn font_fixture() -> Vec<u8> {
    font_file("OpenSans-Regular.ttf")
}

/// Returns the byte offset of the table that tag names in the font bytes.
fn table_offset(font: &[u8], tag: &[u8; 4]) -> usize {
    let count = usize::from(u16::from_be_bytes([font[4], font[5]]));
    (0..count)
        .map(|index| 12 + index * 16)
        .find(|&record| &font[record..record + 4] == tag)
        .map(|record| {
            u32::from_be_bytes([
                font[record + 8],
                font[record + 9],
                font[record + 10],
                font[record + 11],
            ]) as usize
        })
        .unwrap_or_else(|| panic!("the font holds no {} table", String::from_utf8_lossy(tag)))
}

/// Returns the bundled OpenSans font bytes with the vertical metrics that the
/// parameters give.
///
/// The OS/2 table keeps version 4, so the USE_TYPO_METRICS bit stays meaningful.
fn metrics_font(use_typo_metrics: bool, hhea: [i16; 3], typographic: [i16; 3]) -> Vec<u8> {
    let mut font = font_fixture();
    let hhea_offset = table_offset(&font, b"hhea");
    let os2_offset = table_offset(&font, b"OS/2");
    for (index, value) in hhea.iter().enumerate() {
        let at = hhea_offset + 4 + index * 2;
        font[at..at + 2].copy_from_slice(&value.to_be_bytes());
    }
    for (index, value) in typographic.iter().enumerate() {
        let at = os2_offset + 68 + index * 2;
        font[at..at + 2].copy_from_slice(&value.to_be_bytes());
    }
    let selection_at = os2_offset + 62;
    let mut selection = u16::from_be_bytes([font[selection_at], font[selection_at + 1]]);
    if use_typo_metrics {
        selection |= 1 << 7;
    } else {
        selection &= !(1 << 7);
    }
    font[selection_at..selection_at + 2].copy_from_slice(&selection.to_be_bytes());
    font
}

/// Cooks one Font Asset over the Latin capitals from the font bytes and reads
/// the Font Asset back from the Bundle.
fn cooked_font(font: &[u8]) -> FontAsset {
    let vfs = writable_vfs();
    save(&vfs, "/content/font.ttf", font);
    save(
        &vfs,
        "/declarations/font.lua",
        font_config("font", "content/font.ttf", 32, "U+0041").as_bytes(),
    );
    cook(Arc::clone(&vfs)).expect("the tree cooks");
    named(&asset_bytes(&vfs, "/assets/font.asset"), "font")
}

/// Returns the Font Content that the source of the project imports.
fn font_content(vfs: &Vfs) -> FontContent {
    fixture_content(vfs, "OpenSans-Regular.ttf")
}

/// Returns the Font Content that the named font fixture imports to.
fn fixture_content(vfs: &Vfs, name: &str) -> FontContent {
    let path = save(vfs, "/content/font.ttf", &font_file(name));

    FontImporter::new(vfs).import(&path, &Reads::new()).unwrap()
}

fn dependencies() -> DependencyContext {
    DependencyContext::new(
        VfsPath::new("/content/font.ttf").unwrap(),
        AssetId::of(&[b"source"]),
    )
}

fn processor(size: u32, zone: &str) -> FontProcessor {
    FontProcessor::new(FontSettings {
        size: FontSize::new(size).unwrap(),
        zones: BTreeMap::from([("latin".to_owned(), Some(zone.to_owned()))]),
        correct_error: false,
    })
}

/// The Root Declaration of one Font Root Asset of the source over the zone.
fn font_config(name: &str, source: &str, size: u32, zone: &str) -> String {
    format!(
        "  {name} = {{ source = \"/{source}\", cook = Cook.font, size = {size}, zones = {{ latin = \"{zone}\" }}, correct_error = false }},\n"
    )
}

/// The Root Declaration of one Font Root Asset of the source over the zone,
/// with the error correction on.
fn font_config_with_error(name: &str, source: &str, size: u32, zone: &str) -> String {
    format!(
        "  {name} = {{ source = \"/{source}\", cook = Cook.font, size = {size}, zones = {{ latin = \"{zone}\" }}, correct_error = true }},\n"
    )
}

/// Returns the Bundle Name and declaration text of every declaration file below
/// the directory, ascending by Bundle Name.
fn collect_declarations(
    vfs: &Vfs,
    directory: &VfsPath,
    prefix: &str,
    declarations: &mut Vec<(String, String)>,
) {
    let entries = vfs
        .read_dir(directory)
        .unwrap_or_else(|error| panic!("{} lists: {error}", directory.as_str()));
    for entry in entries {
        let path = if directory.as_str() == "/" {
            format!("/{}", entry.name)
        } else {
            format!("{}/{}", directory.as_str(), entry.name)
        };
        let path = VfsPath::new(&path).expect("the entry path holds");
        if entry.is_dir {
            collect_declarations(
                vfs,
                &path,
                &format!("{prefix}{}/", entry.name),
                declarations,
            );
        } else if let Some(stem) = entry.name.strip_suffix(".lua") {
            let bytes = vfs.load(&path).expect("the declaration reads");
            let declaration = String::from_utf8(bytes.to_vec()).expect("the declaration is text");
            declarations.push((format!("{prefix}{stem}"), declaration));
        }
    }
}

/// Writes the Asset Script from the declaration files of the VFS.
fn compose_script(vfs: &Vfs) {
    let root = VfsPath::new("/declarations").expect("the declaration path holds");
    if vfs.read_dir(&root).is_err() {
        return;
    }
    let mut declarations = Vec::new();
    collect_declarations(vfs, &root, "", &mut declarations);
    declarations.sort_by(|left, right| left.0.cmp(&right.0));
    let mut text = String::new();
    for (name, declaration) in declarations {
        text.push_str(&format!("build(\"{name}\", {{\n{declaration}\n}})\n"));
    }
    save(vfs, "/assets.lua", text.as_bytes());
}

fn cook(vfs: Arc<Vfs>) -> Result<CookOutcome, CookFailuresError> {
    compose_script(&vfs);
    AssetCooker::new(
        Arc::clone(&vfs),
        VfsPath::new("/assets.lua").unwrap(),
        VfsPath::new("/assets").unwrap(),
        Arc::new(ProcessorRegistry::new()),
    )
    .expect("the cooker starts")
    .cook()
}

fn cook_debug(vfs: Arc<Vfs>) -> Result<CookOutcome, CookFailuresError> {
    compose_script(&vfs);
    AssetCooker::new(
        Arc::clone(&vfs),
        VfsPath::new("/assets.lua").unwrap(),
        VfsPath::new("/assets").unwrap(),
        Arc::new(ProcessorRegistry::new()),
    )
    .expect("the cooker starts")
    .with_mode(CookMode::Debug)
    .cook()
}

fn asset_bytes(vfs: &Vfs, path: &str) -> Vec<u8> {
    vfs.load(&VfsPath::new(path).unwrap())
        .unwrap_or_else(|error| panic!("{path} does not load: {error}"))
        .to_vec()
}

/// Returns the one failure that a cook reported.
fn only(result: Result<CookOutcome, CookFailuresError>) -> CookError {
    let mut failures = result.expect_err("the cook reports a failure").into_iter();
    let error = failures.next().expect("the cook reports one failure");
    assert!(
        failures.next().is_none(),
        "the cook reports one failure, and {error} is not the only one"
    );
    error
}

/// Decodes the entry that the name reaches in the Bundle that the bytes hold.
fn named<A: assets::Asset>(bytes: &[u8], name: &str) -> A {
    let file = AssetFile::open(bytes).expect("the file is a bundle");
    let reference = file
        .find::<A>(name)
        .unwrap_or_else(|| panic!("the bundle holds no asset named {name}"));
    file.load(reference)
        .unwrap_or_else(|error| panic!("the asset named {name} does not load: {error}"))
}

/// Decodes the Member that the ref names in the file that the bytes hold.
fn resolve<A: assets::Asset>(bytes: &[u8], reference: AssetRef<A>) -> A {
    let file = AssetFile::open(bytes).expect("the file is a bundle");
    file.load(reference).expect("the ref reaches its target")
}

/// Returns the freshness that a validation of the Bundle at the path reports.
fn freshness(vfs: Arc<Vfs>, path: &str) -> Freshness {
    let bundle = VfsPath::new(path).expect("the Bundle path holds");
    let name = path
        .rsplit('/')
        .next()
        .expect("the path names a Bundle")
        .trim_end_matches(".asset")
        .to_owned();
    let registry = ProcessorRegistry::new();
    let plan = script::execute(
        Arc::clone(&vfs),
        &VfsPath::new("/assets.lua").expect("the script path holds"),
        &registry,
        CookMode::Release,
    )
    .expect("the Asset Script resolves");
    let declared = plan
        .bundles()
        .iter()
        .find(|declared| declared.name().as_str() == name)
        .expect("the script declares the Bundle");
    Validator::new(Arc::clone(&vfs))
        .validate_roots(&bundle, declared.roots())
        .freshness
}

fn assert_close(actual: f32, expected: f32, what: &str) {
    assert!(
        (actual - expected).abs() < 1e-5,
        "the {what} is {actual}, not {expected}"
    );
}

static RECORDS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static CAPTURE: Once = Once::new();

struct Recorder;

impl log::Log for Recorder {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &log::Record<'_>) {
        RECORDS.lock().push(record.args().to_string());
    }

    fn flush(&self) {}
}

fn capture_records() {
    CAPTURE.call_once(|| {
        log::set_logger(&Recorder).expect("the logger is installed once per test binary");
        log::set_max_level(log::LevelFilter::Warn);
    });
}

fn clear_records() {
    RECORDS.lock().clear();
}

fn records() -> Vec<String> {
    RECORDS.lock().clone()
}

#[test]
fn font_content_holds_the_tables_of_the_font() {
    let vfs = writable_vfs();

    let content = font_content(&vfs);

    assert_eq!(content.units_per_em(), 2048, "the units per em");
    assert_eq!(content.ascender(), 2189, "the ascender in design units");
    assert_eq!(content.descender(), -600, "the descender in design units");
    assert_eq!(content.line_gap(), 0, "the line gap in design units");
    assert_eq!(
        content.glyph_id(u32::from('A')),
        Some(36),
        "the glyph id of U+0041"
    );
    assert_eq!(
        content.advance(36),
        Some(1295),
        "the advance of the glyph of U+0041"
    );
    let outline = content
        .outline(36)
        .expect("the glyph of U+0041 has a contour");
    assert_eq!(
        outline.bounds(),
        [0.0, 0.0, 1293.0, 1468.0],
        "the outline bounds of U+0041"
    );
    assert!(
        !outline.contours().is_empty(),
        "the outline of U+0041 holds contours"
    );
    assert!(
        content.kerning().is_empty(),
        "OpenSans has no kern feature and no kern table, so it carries no pair"
    );
}

#[test]
fn a_source_without_a_font_extension_fails_the_import() {
    let vfs = writable_vfs();

    for path in ["/content/font.txt", "/content/font.woff", "/content/font"] {
        save(&vfs, path, &font_fixture());

        let error = FontImporter::new(&vfs)
            .import(&VfsPath::new(path).unwrap(), &Reads::new())
            .expect_err("a source whose extension is not .ttf or .otf does not import");

        assert!(
            matches!(&error, AssetImportError::UnsupportedExtension { path: refused } if refused == &VfsPath::new(path).unwrap()),
            "the error does not name the refused source: {error:?}"
        );
        assert!(
            error.to_string().contains(path),
            "the message names the source: {error}"
        );
    }
}

#[test]
fn a_font_cook_writes_a_font_asset_with_its_atlas() {
    let vfs = writable_vfs();
    save(&vfs, "/content/font.ttf", &font_fixture());
    save(
        &vfs,
        "/declarations/font.lua",
        font_config("font", "content/font.ttf", 32, "U+0041..U+005A").as_bytes(),
    );

    cook(Arc::clone(&vfs)).expect("the tree cooks");

    let bytes = asset_bytes(&vfs, "/assets/font.asset");
    let file = AssetFile::open(&bytes).expect("the file is a bundle");
    assert_eq!(
        file.len(),
        2,
        "the bundle holds the Font Asset and the atlas Image Asset that it references"
    );
    let font: FontAsset = named(&bytes, "font");

    assert_close(
        font.metrics().ascender,
        2189.0 / 2048.0,
        "ascender in em units against the font ascender 2189/2048",
    );
    assert_close(
        font.metrics().descender,
        -600.0 / 2048.0,
        "descender in em units against the font descender -600/2048",
    );
    assert_close(font.metrics().line_gap, 0.0, "line gap in em units");
    assert_close(
        font.metrics().space_advance,
        532.0 / 2048.0,
        "space advance in em units against the font advance 532/2048",
    );
    assert_close(
        font.metrics().field_range_em,
        9.0 / 32.0,
        "field range in em units against the 9 texel range over size 32",
    );

    let codepoints: Vec<u32> = font.glyphs().iter().map(|glyph| glyph.codepoint).collect();
    let expected: Vec<u32> = (0x41..=0x5A).collect();
    assert_eq!(
        codepoints, expected,
        "the glyph table holds one Glyph per mapped codepoint, sorted by codepoint"
    );

    let highest = *codepoints.last().expect("the zone maps glyphs");
    let block_count = (highest >> 6) as usize + 1;
    assert_eq!(
        font.blocks().len(),
        block_count + 1,
        "the block index holds one entry per 64 codepoints plus the sentinel"
    );
    assert_eq!(
        *font
            .blocks()
            .last()
            .expect("the block index holds a sentinel"),
        font.glyphs().len() as u32,
        "the sentinel equals the glyph count"
    );
    for (block, &start) in font.blocks().iter().enumerate().take(block_count) {
        let expected = font
            .glyphs()
            .iter()
            .position(|glyph| glyph.codepoint >= (block as u32) << 6)
            .unwrap_or(font.glyphs().len()) as u32;
        assert_eq!(
            start, expected,
            "block {block} holds the index of the first glyph at or above its start codepoint"
        );
    }
    assert_eq!(
        font.glyph(0x41).map(|glyph| glyph.codepoint),
        Some(0x41),
        "the block lookup finds the glyph of U+0041"
    );
    assert!(
        font.glyph(0x20).is_none(),
        "the block lookup reports no glyph below the zone"
    );
    assert!(
        font.glyph(0x5B).is_none(),
        "the block lookup reports no glyph above the zone"
    );

    let atlas: ImageAsset = resolve(&bytes, font.atlas());
    let pages = 1 + font
        .glyphs()
        .iter()
        .map(|glyph| u32::from(glyph.layer))
        .max()
        .unwrap_or(0);
    assert_eq!(
        atlas.layer_count(),
        pages,
        "the atlas layer count is the number of pages"
    );
    assert_eq!(
        atlas.size().extent(),
        [1024, 1024, 1],
        "an atlas page is 1024 by 1024 texels"
    );
    assert_eq!(
        atlas.format(),
        vk::Format::R8G8B8A8_UNORM,
        "the atlas is requested with purpose NonColor and no compression"
    );
    assert_eq!(
        atlas.mip_count(),
        1,
        "the atlas is requested with no mip levels"
    );
}

#[test]
fn a_glyph_plane_bounds_match_the_field_rect_of_the_cooked_atlas() {
    let vfs = writable_vfs();
    let content = font_content(&vfs);

    let asset = processor(32, "U+0041..U+005A")
        .process(Arc::new(content), &mut dependencies())
        .expect("the font processor cooks the zone");

    let size = 32.0f32;
    let pages = 1 + asset
        .glyphs()
        .iter()
        .map(|glyph| u32::from(glyph.layer))
        .max()
        .unwrap_or(0);
    for glyph in asset.glyphs() {
        let width = glyph.plane_bounds[2] - glyph.plane_bounds[0];
        let height = glyph.plane_bounds[1] - glyph.plane_bounds[3];
        assert_close(
            width,
            f32::from(glyph.w) / size,
            &format!(
                "plane width of U+{:04X} against its field rect width",
                glyph.codepoint
            ),
        );
        assert_close(
            height,
            f32::from(glyph.h) / size,
            &format!(
                "plane height of U+{:04X} against its field rect height",
                glyph.codepoint
            ),
        );
        assert!(
            glyph.w <= 48 && glyph.h <= 48,
            "the field rect of U+{:04X} fits the 48 texel cell: {} by {}",
            glyph.codepoint,
            glyph.w,
            glyph.h
        );
        assert!(
            u32::from(glyph.x) + u32::from(glyph.w) <= 1024
                && u32::from(glyph.y) + u32::from(glyph.h) <= 1024,
            "the field rect of U+{:04X} lies inside its 1024 by 1024 page",
            glyph.codepoint
        );
        assert!(
            u32::from(glyph.layer) < pages,
            "the layer of U+{:04X} names one of the {} pages",
            glyph.codepoint,
            pages
        );
    }
}

#[test]
#[ignore = "cooks 702 Glyphs; run with -- --ignored"]
fn a_glyph_set_larger_than_one_page_cooks_several_layers() {
    let vfs = writable_vfs();
    save(&vfs, "/content/font.ttf", &font_fixture());
    save(
        &vfs,
        "/declarations/font.lua",
        font_config("font", "content/font.ttf", 8, "U+0000..U+04FF").as_bytes(),
    );

    cook(Arc::clone(&vfs)).expect("the tree cooks");

    let bytes = asset_bytes(&vfs, "/assets/font.asset");
    let asset: FontAsset = named(&bytes, "font");
    let layers = 1 + asset
        .glyphs()
        .iter()
        .map(|glyph| u32::from(glyph.layer))
        .max()
        .unwrap_or(0);
    assert!(
        layers > 1,
        "a set larger than one page cooks into several layers, not {layers}"
    );
    let atlas: ImageAsset = resolve(&bytes, asset.atlas());
    assert_eq!(
        atlas.layer_count(),
        layers,
        "the atlas layer count is the number of pages"
    );
    assert!(
        asset
            .glyphs()
            .iter()
            .all(|glyph| u32::from(glyph.layer) < layers),
        "every Glyph layer index is within the layer count"
    );
    for (index, first) in asset.glyphs().iter().enumerate() {
        assert!(
            u32::from(first.x) + u32::from(first.w) <= 1024
                && u32::from(first.y) + u32::from(first.h) <= 1024,
            "the field rect of U+{:04X} lies inside its page",
            first.codepoint
        );
        for second in &asset.glyphs()[index + 1..] {
            if second.layer != first.layer {
                continue;
            }
            let apart = u32::from(first.x) + u32::from(first.w) + 2 <= u32::from(second.x)
                || u32::from(second.x) + u32::from(second.w) + 2 <= u32::from(first.x)
                || u32::from(first.y) + u32::from(first.h) + 2 <= u32::from(second.y)
                || u32::from(second.y) + u32::from(second.h) + 2 <= u32::from(first.y);
            assert!(
                apart,
                "the field rects of U+{:04X} and U+{:04X} of layer {} are at least 2 texels apart",
                first.codepoint, second.codepoint, first.layer
            );
        }
    }
}

/// Returns the bundled OpenSans font bytes with one cmap subtable that maps
/// every codepoint from U+E000 to U+10FFFD to the glyph of U+0041.
fn many_glyphs_font() -> Vec<u8> {
    let mut font = font_fixture();
    let cmap_offset = table_offset(&font, b"cmap");
    let records_start = cmap_offset + 4;
    let records_count = usize::from(u16::from_be_bytes([
        font[cmap_offset + 2],
        font[cmap_offset + 3],
    ]));
    let mut records: Vec<usize> = (0..records_count)
        .map(|index| records_start + index * 8)
        .filter(|&record| font[record..record + 4] == [0, 3, 0, 1])
        .collect();
    assert_eq!(records.len(), 1, "the fixture holds one Windows BMP cmap");
    let record = records.pop().expect("the record exists");
    let subtable = cmap_offset
        + u32::from_be_bytes([
            font[record + 4],
            font[record + 5],
            font[record + 6],
            font[record + 7],
        ]) as usize;
    assert_eq!(
        u16::from_be_bytes([font[subtable], font[subtable + 1]]),
        4,
        "the fixture cmap is a format 4 subtable"
    );
    // A format 13 subtable that maps the whole range to glyph 36, the glyph of
    // U+0041, so every codepoint of the range has a contour.
    let mut format13 = Vec::new();
    format13.extend_from_slice(&13u16.to_be_bytes()); // format
    format13.extend_from_slice(&0u16.to_be_bytes()); // reserved
    format13.extend_from_slice(&28u32.to_be_bytes()); // length
    format13.extend_from_slice(&0u32.to_be_bytes()); // language
    format13.extend_from_slice(&1u32.to_be_bytes()); // group count
    format13.extend_from_slice(&0xE000u32.to_be_bytes());
    format13.extend_from_slice(&(0x10FFFDu32 - 0xE000).to_be_bytes());
    format13.extend_from_slice(&36u32.to_be_bytes());
    font[subtable..subtable + format13.len()].copy_from_slice(&format13);
    // The record now names platform 3 encoding 10, the Unicode full repertoire.
    font[record + 2..record + 4].copy_from_slice(&10u16.to_be_bytes());
    font
}

#[test]
#[ignore = "maps 1M codepoints; run with -- --ignored"]
fn a_glyph_set_above_256_pages_fails_the_cook_naming_the_layer_count() {
    let vfs = writable_vfs();
    save(&vfs, "/content/font.ttf", &many_glyphs_font());
    save(
        &vfs,
        "/declarations/font.lua",
        font_config("font", "content/font.ttf", 32, "U+E000..U+10FFFD").as_bytes(),
    );

    let error = only(cook(Arc::clone(&vfs)));
    let message = error.to_string();
    let CookError::Process {
        error: AssetProcessingError::LayerLimit { layers },
        ..
    } = &error
    else {
        panic!("the failure names the layer limit: {error:?}");
    };
    assert!(
        *layers > 256,
        "the failure names the layer count above 256: {layers}"
    );
    assert!(
        message.contains(&layers.to_string()),
        "the message names the layer count {layers} that the Glyphs need: {message}"
    );
}

#[test]
fn a_glyph_set_that_fits_one_page_keeps_every_rect_in_that_page() {
    let vfs = writable_vfs();
    save(&vfs, "/content/font.ttf", &font_fixture());
    save(
        &vfs,
        "/declarations/font.lua",
        font_config("font", "content/font.ttf", 32, "U+0041..U+005A").as_bytes(),
    );

    cook(Arc::clone(&vfs)).expect("the tree cooks");

    let bytes = asset_bytes(&vfs, "/assets/font.asset");
    let font: FontAsset = named(&bytes, "font");
    let atlas: ImageAsset = resolve(&bytes, font.atlas());
    assert_eq!(atlas.layer_count(), 1, "the Glyphs fit one page");
    for glyph in font.glyphs() {
        assert_eq!(glyph.layer, 0, "every Glyph names layer 0");
        assert!(
            u32::from(glyph.x) + u32::from(glyph.w) <= 1024
                && u32::from(glyph.y) + u32::from(glyph.h) <= 1024,
            "the field rect of U+{:04X} stays within the page",
            glyph.codepoint
        );
    }
}

#[test]
fn a_space_has_no_glyph_and_its_advance_goes_to_the_header() {
    let vfs = writable_vfs();
    let content = font_content(&vfs);

    let asset = processor(32, "U+0020..U+007E")
        .process(Arc::new(content), &mut dependencies())
        .expect("the font processor cooks the zone");

    assert_eq!(
        asset.glyphs().len(),
        94,
        "the zone holds 95 codepoints and U+0020 has no contour, so it gets no Glyph entry"
    );
    assert!(
        asset.glyphs().iter().all(|glyph| glyph.codepoint != 0x20),
        "the codepoint of the space gets no Glyph entry"
    );
    assert_eq!(
        asset.glyphs()[0].codepoint,
        0x21,
        "the first glyph of the zone follows the space"
    );
    assert_close(
        asset.metrics().space_advance,
        532.0 / 2048.0,
        "space advance in em units",
    );
}

#[test]
fn a_glyph_whose_box_leaves_no_distance_range_fails_processing() {
    let vfs = writable_vfs();
    let content = font_content(&vfs);

    let error = processor(40, "U+0478")
        .process(Arc::new(content), &mut dependencies())
        .expect_err("the widest glyph leaves one texel of range at size 40");

    assert!(
        matches!(
            error,
            AssetProcessingError::DistanceRange {
                codepoint: 0x0478,
                size: 40
            }
        ),
        "the error names the glyph and the size: {error:?}"
    );
    let message = error.to_string();
    assert!(
        message.contains("U+0478") && message.contains("40"),
        "the message names the glyph and the size: {message}"
    );
}

#[test]
fn font_settings_canonical_text_names_the_processor_and_both_fields() {
    let settings = FontSettings {
        size: FontSize::new(32).unwrap(),
        zones: BTreeMap::from([("latin".to_owned(), Some("U+0041..U+005A".to_owned()))]),
        correct_error: false,
    };

    let text = settings.canonical();

    assert!(
        text.starts_with("font;"),
        "the canonical text names the font processor: {text}"
    );
    assert!(
        text.contains("size=32"),
        "the canonical text names the size field: {text}"
    );
    assert!(
        text.contains("zones="),
        "the canonical text names the zones field: {text}"
    );
    let other_zone = FontSettings {
        size: FontSize::new(32).unwrap(),
        zones: BTreeMap::from([("latin".to_owned(), Some("U+0061..U+007A".to_owned()))]),
        correct_error: false,
    };
    assert_ne!(
        text,
        other_zone.canonical(),
        "two different zones produce different canonical text"
    );
    let other_size = FontSettings {
        size: FontSize::new(40).unwrap(),
        zones: settings.zones.clone(),
        correct_error: false,
    };
    assert_ne!(
        text,
        other_size.canonical(),
        "two different sizes produce different canonical text"
    );
}

/// Returns the RGBA texels of the atlas page of layer 0.
fn page_texels(atlas: &ImageAsset) -> &[u8] {
    atlas.get(0, 0).expect("the atlas holds mip 0 of layer 0")
}

/// Returns the RGBA texel of glyph at the column and row that are relative to
/// its field rect.
fn texel_at(texels: &[u8], glyph: &Glyph, column: u32, row: u32) -> [u8; 4] {
    let offset = ((u32::from(glyph.y) + row) * 1024 + u32::from(glyph.x) + column) as usize * 4;
    [
        texels[offset],
        texels[offset + 1],
        texels[offset + 2],
        texels[offset + 3],
    ]
}

#[test]
fn the_atlas_holds_the_distance_field_of_every_glyph() {
    let vfs = writable_vfs();
    let content = font_content(&vfs);
    save(
        &vfs,
        "/declarations/font.lua",
        "  font = { source = \"/content/font.ttf\", cook = Cook.font, size = 32, zones = { i = \"U+0049\", w = \"U+0057\" }, correct_error = false },\n".as_bytes(),
    );
    cook(Arc::clone(&vfs)).expect("the tree cooks");
    let bytes = asset_bytes(&vfs, "/assets/font.asset");
    let font: FontAsset = named(&bytes, "font");
    let atlas: ImageAsset = resolve(&bytes, font.atlas());
    let texels = page_texels(&atlas);
    let size = 32.0f32;
    let range = font.metrics().field_range_em * size;
    assert_close(range, 9.0, "distance range in texels");

    assert_eq!(
        atlas.layer_count(),
        1,
        "two Glyphs fit one 1024 by 1024 atlas page, so the atlas holds one layer"
    );
    assert!(
        font.glyphs().iter().all(|glyph| glyph.layer == 0),
        "every Glyph of a single page atlas names layer 0"
    );
    for (index, first) in font.glyphs().iter().enumerate() {
        for second in &font.glyphs()[index + 1..] {
            let apart = u32::from(first.x) + u32::from(first.w) + 2 <= u32::from(second.x)
                || u32::from(second.x) + u32::from(second.w) + 2 <= u32::from(first.x)
                || u32::from(first.y) + u32::from(first.h) + 2 <= u32::from(second.y)
                || u32::from(second.y) + u32::from(second.h) + 2 <= u32::from(first.y);
            assert!(
                apart,
                "the field rects of U+{:04X} and U+{:04X} are at least 2 texels apart",
                first.codepoint, second.codepoint
            );
        }
    }

    let thick = font.glyph(0x49).expect("the zone maps U+0049");
    let dense = font.glyph(0x57).expect("the zone maps U+0057");
    for glyph in [thick, dense] {
        for (column, row) in [
            (0, 0),
            (u32::from(glyph.w) - 1, 0),
            (0, u32::from(glyph.h) - 1),
            (u32::from(glyph.w) - 1, u32::from(glyph.h) - 1),
        ] {
            let corner = texel_at(texels, glyph, column, row);
            assert_eq!(
                corner, [0; 4],
                "the corner at column {column} row {row} of U+{:04X} holds the flat outside value",
                glyph.codepoint
            );
        }
        let mut lowest = [255u8; 4];
        let mut highest = [0u8; 4];
        for row in 0..u32::from(glyph.h) {
            for column in 0..u32::from(glyph.w) {
                let texel = texel_at(texels, glyph, column, row);
                for channel in 0..4 {
                    lowest[channel] = lowest[channel].min(texel[channel]);
                    highest[channel] = highest[channel].max(texel[channel]);
                }
            }
        }
        for channel in 0..4 {
            assert!(
                lowest[channel] < 128 && highest[channel] > 128,
                "channel {channel} of the field of U+{:04X} crosses the middle value: {} through {}",
                glyph.codepoint,
                lowest[channel],
                highest[channel]
            );
        }
    }

    let ink = content
        .outline(content.glyph_id(0x49).expect("the font maps U+0049"))
        .expect("U+0049 has a contour")
        .bounds();
    let scale = size / f32::from(content.units_per_em());
    let left = range;
    let right = left + (ink[2] - ink[0]) * scale;
    let row = u32::from(thick.h) / 2;
    let middle = u32::from(thick.w) / 2;
    let interior = texel_at(texels, thick, middle, row);
    assert!(
        interior[3] > 128,
        "the texel inside the stem of U+0049 is positive: {}",
        interior[3]
    );
    let exterior = texel_at(texels, thick, 0, row);
    assert!(
        exterior[3] < 128,
        "the texel beside the stem of U+0049 is negative: {}",
        exterior[3]
    );
    let mut crossed = false;
    let mut below = 0u8;
    for column in 0..u32::from(thick.w) {
        let center = column as f32 + 0.5;
        let signed = if center < left {
            center - left
        } else if center > right {
            right - center
        } else {
            (center - left).min(right - center)
        };
        let expected = ((signed / range + 0.5).clamp(0.0, 1.0) * 255.0).floor();
        let alpha = texel_at(texels, thick, column, row)[3];
        assert!(
            (f32::from(alpha) - expected).abs() <= 1.0,
            "the field of U+0049 at column {column} of row {row} is {alpha}, not the value {expected} of the signed distance {signed} over the range {range}"
        );
        if crossed {
            continue;
        }
        if signed < 0.0 {
            below = alpha;
        } else {
            crossed = true;
            assert!(
                below < 128 && alpha > 128,
                "the edge of U+0049 sits between the texels {below} and {alpha}"
            );
        }
    }
    assert!(crossed, "the row of U+0049 crosses the stem edge");
}

#[test]
fn two_zones_cook_two_font_assets() {
    let vfs = writable_vfs();
    save(&vfs, "/content/font.ttf", &font_fixture());
    save(
        &vfs,
        "/declarations/font.lua",
        font_config("font", "content/font.ttf", 32, "U+0041").as_bytes(),
    );
    cook(Arc::clone(&vfs)).expect("the tree cooks");
    let first = asset_bytes(&vfs, "/assets/font.asset");
    let first_id = AssetFile::open(&first)
        .expect("the file is a bundle")
        .find::<FontAsset>("font")
        .expect("the bundle names the font")
        .id();

    save(
        &vfs,
        "/declarations/font.lua",
        font_config("font", "content/font.ttf", 32, "U+0061").as_bytes(),
    );
    cook(Arc::clone(&vfs)).expect("the tree cooks again");
    let second = asset_bytes(&vfs, "/assets/font.asset");
    let second_id = AssetFile::open(&second)
        .expect("the file is a bundle")
        .find::<FontAsset>("font")
        .expect("the bundle names the font")
        .id();

    assert_ne!(
        first_id, second_id,
        "two zones give the Font Asset two Asset Ids"
    );
    assert_ne!(first, second, "the zone reaches the cooked payload");
}

#[test]
fn a_font_source_with_a_foreign_extension_fails_the_cook() {
    let vfs = writable_vfs();
    save(&vfs, "/content/font.txt", &font_fixture());
    save(
        &vfs,
        "/declarations/font.lua",
        font_config("font", "content/font.txt", 32, "U+0041..U+005A").as_bytes(),
    );

    let error = only(cook(Arc::clone(&vfs)));
    let message = error.to_string();

    assert!(
        matches!(
            &error,
            CookError::Import {
                error: AssetImportError::UnsupportedExtension { .. },
                ..
            }
        ),
        "{error:?}"
    );
    assert!(
        message.contains("/content/font.txt"),
        "the failure names the source: {message}"
    );
    assert!(
        message.contains("/assets.lua"),
        "the failure names the Asset Script: {message}"
    );
}

#[test]
fn a_changed_font_file_makes_the_font_member_stale() {
    let directory = tempfile::tempdir().expect("the directory holds");
    let vfs = directory_vfs(&directory);
    save(&vfs, "/content/font.ttf", &font_fixture());
    save(
        &vfs,
        "/declarations/font.lua",
        font_config("font", "content/font.ttf", 32, "U+0041..U+005A").as_bytes(),
    );

    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");
    assert_eq!(
        freshness(Arc::clone(&vfs), "/assets/font"),
        Freshness::Checked { stale: Vec::new() },
        "a Member whose font did not change is current"
    );

    let mut changed = font_fixture();
    changed.push(0);
    save(&vfs, "/content/font.ttf", &changed);

    let Freshness::Checked { stale } = freshness(Arc::clone(&vfs), "/assets/font") else {
        panic!("a Debug Bundle keeps a Bundle Record, so its freshness is checked");
    };
    assert!(
        stale
            .iter()
            .any(|member| member.name.as_deref() == Some("font")),
        "the font file is in the Read Set of the Font Asset Member: {stale:?}"
    );
}

/// Returns a Font Processor over the named Zones.
fn zones_processor(size: u32, zones: &[(&str, &str)]) -> FontProcessor {
    FontProcessor::new(FontSettings {
        size: FontSize::new(size).unwrap(),
        zones: zones
            .iter()
            .map(|(name, range)| ((*name).to_owned(), Some((*range).to_owned())))
            .collect(),
        correct_error: false,
    })
}

#[test]
fn two_zones_that_share_codepoints_give_one_glyph_per_codepoint() {
    let vfs = writable_vfs();
    let content = font_content(&vfs);

    let asset = zones_processor(
        32,
        &[("upper", "U+0041..U+005A"), ("latin", "U+0041..U+007E")],
    )
    .process(Arc::new(content), &mut dependencies())
    .expect("the font processor cooks the zones");

    let codepoints: Vec<u32> = asset.glyphs().iter().map(|glyph| glyph.codepoint).collect();
    let mut unique = codepoints.clone();
    unique.dedup();
    assert_eq!(
        codepoints, unique,
        "two zones that share codepoints give one Glyph per codepoint, not two"
    );
    let counted = codepoints
        .iter()
        .filter(|&&codepoint| (0x41..=0x5A).contains(&codepoint))
        .count();
    assert_eq!(
        counted, 26,
        "the shared codepoints appear once each in the glyph table"
    );
    assert_eq!(
        codepoints
            .iter()
            .filter(|&&codepoint| (0x61..=0x7E).contains(&codepoint))
            .count(),
        30,
        "the glyph table keeps the codepoints that only the wider zone reaches"
    );
}

#[test]
fn a_zone_the_font_does_not_cover_leaves_no_glyph_and_warns_naming_the_zone() {
    let vfs = writable_vfs();
    save(&vfs, "/content/font.ttf", &font_fixture());
    save(
        &vfs,
        "/declarations/font.lua",
        "  font = { source = \"/content/font.ttf\", cook = Cook.font, size = 32, zones = { cjk = \"U+4E00..U+4E0F\", latin = \"U+0041..U+005A\" }, correct_error = false },\n"
            .as_bytes(),
    );
    capture_records();
    clear_records();

    cook(Arc::clone(&vfs)).expect("the font processor cooks the zone that the font covers");

    let bytes = asset_bytes(&vfs, "/assets/font.asset");
    let font: FontAsset = named(&bytes, "font");
    assert!(
        font.glyphs().iter().all(|glyph| glyph.codepoint < 0x4E00),
        "no Glyph comes from the Zone that the font does not cover"
    );
    assert_eq!(
        font.glyphs().len(),
        26,
        "the glyph table holds the Glyphs of the Zone that the font covers"
    );
    let warned = records();
    assert!(
        warned
            .iter()
            .any(|record| record.contains("cjk") && record.to_lowercase().contains("zone")),
        "the cook warns about the Zone that the font does not cover: {warned:?}"
    );
}

#[test]
fn a_size_that_puts_the_range_under_two_fails_the_cook() {
    let vfs = writable_vfs();
    save(&vfs, "/content/font.ttf", &font_fixture());
    save(
        &vfs,
        "/declarations/font.lua",
        font_config("font", "content/font.ttf", 39, "U+0478").as_bytes(),
    );

    let error = only(cook(Arc::clone(&vfs)));

    assert!(
        matches!(
            &error,
            CookError::Process {
                error: AssetProcessingError::DistanceRange {
                    codepoint: 0x0478,
                    size: 39
                },
                ..
            }
        ),
        "the failure names the Glyph and the size: {error:?}"
    );
    let message = error.to_string();
    assert!(
        message.contains("U+0478") && message.contains("39"),
        "the message names the glyph and the size to lower: {message}"
    );
}

#[test]
fn a_size_at_the_boundary_that_yields_a_range_of_two_cooks() {
    let vfs = writable_vfs();
    save(&vfs, "/content/font.ttf", &font_fixture());
    save(
        &vfs,
        "/declarations/font.lua",
        font_config("font", "content/font.ttf", 38, "U+0478").as_bytes(),
    );

    cook(Arc::clone(&vfs)).expect("a range of exactly 2 texels cooks");

    let bytes = asset_bytes(&vfs, "/assets/font.asset");
    let font: FontAsset = named(&bytes, "font");
    assert_close(
        font.metrics().field_range_em,
        2.0 / 38.0,
        "field range in em units against the 2 texel range over size 38",
    );
}

#[test]
fn a_font_with_use_typo_metrics_reports_the_typographic_metrics() {
    let font = metrics_font(true, [2000, -500, 100], [1900, -400, 50]);

    let asset = cooked_font(&font);

    assert_close(
        asset.metrics().ascender,
        1900.0 / 2048.0,
        "ascender in em units against the OS/2 typographic ascender 1900/2048",
    );
    assert_close(
        asset.metrics().descender,
        -400.0 / 2048.0,
        "descender in em units against the OS/2 typographic descender -400/2048",
    );
    assert_close(
        asset.metrics().line_gap,
        50.0 / 2048.0,
        "line gap in em units against the OS/2 typographic line gap 50/2048",
    );
}

#[test]
fn a_font_without_use_typo_metrics_reports_the_hhea_metrics() {
    let font = metrics_font(false, [2000, -500, 100], [1900, -400, 50]);

    let asset = cooked_font(&font);

    assert_close(
        asset.metrics().ascender,
        2000.0 / 2048.0,
        "ascender in em units against the hhea ascender 2000/2048",
    );
    assert_close(
        asset.metrics().descender,
        -500.0 / 2048.0,
        "descender in em units against the hhea descender -500/2048",
    );
    assert_close(
        asset.metrics().line_gap,
        100.0 / 2048.0,
        "line gap in em units against the hhea line gap 100/2048",
    );
}

#[test]
fn a_font_without_use_typo_metrics_keeps_the_hhea_values_when_one_is_zero() {
    let font = metrics_font(false, [0, -500, 0], [1900, -400, 50]);

    let asset = cooked_font(&font);

    assert_close(
        asset.metrics().ascender,
        0.0,
        "ascender in em units against the hhea ascender 0/2048",
    );
    assert_close(
        asset.metrics().descender,
        -500.0 / 2048.0,
        "descender in em units against the hhea descender -500/2048",
    );
    assert_close(
        asset.metrics().line_gap,
        0.0,
        "line gap in em units against the hhea line gap 0/2048",
    );
}

#[test]
fn the_line_height_of_the_vertical_metrics_is_positive() {
    let size = 32.0f32;
    for use_typo_metrics in [true, false] {
        let asset = cooked_font(&metrics_font(
            use_typo_metrics,
            [2000, -500, 100],
            [1900, -400, 50],
        ));
        let line_height = (asset.metrics().ascender - asset.metrics().descender
            + asset.metrics().line_gap)
            * size;

        assert!(
            line_height > 0.0,
            "the line height at size 32 is {line_height} pixels when USE_TYPO_METRICS is {use_typo_metrics}"
        );
    }
}

#[test]
fn kerning_pairs_of_a_kern_table_cook_in_em_units() {
    let vfs = writable_vfs();
    save(&vfs, "/content/font.ttf", &font_file("kern.ttf"));
    let content = fixture_content(&vfs, "kern.ttf");

    let asset = zones_processor(32, &[("latin", "U+0020..U+007E")])
        .process(Arc::new(content), &mut dependencies())
        .expect("the font processor cooks the kerning font");

    let value = asset
        .kern_value(u32::from('A'), u32::from('V'))
        .expect("the font holds the pair A V");
    assert_close(
        value,
        -80.0 / 2048.0,
        "the kerning value in em units against the kern table value -80/2048",
    );
    let pairs: Vec<(u32, u32)> = asset
        .kern()
        .iter()
        .map(|pair| (pair.left, pair.right))
        .collect();
    let mut sorted = pairs.clone();
    sorted.sort_by_key(|&(left, right)| (left, right));
    assert_eq!(
        pairs, sorted,
        "the kerning table is sorted by the left then the right codepoint"
    );
    assert!(
        asset.kern_value(u32::from('A'), u32::from('A')).is_none(),
        "a pair the font holds no value for is absent"
    );
}

#[test]
fn a_kerning_pair_outside_the_cooked_zone_is_not_stored() {
    let vfs = writable_vfs();
    save(&vfs, "/content/font.ttf", &font_file("kern.ttf"));
    let content = fixture_content(&vfs, "kern.ttf");

    let asset = zones_processor(32, &[("capitals", "U+0041..U+005A")])
        .process(Arc::new(content), &mut dependencies())
        .expect("the font processor cooks the capitals only");

    assert!(
        asset.kern_value(u32::from('A'), u32::from('V')).is_some(),
        "the pair whose both codepoints are cooked is stored"
    );
    assert!(
        asset.kern_value(u32::from(' '), u32::from('A')).is_none(),
        "the pair that names the space is not stored, because space has no Glyph"
    );
    assert!(
        asset
            .kern()
            .iter()
            .all(|pair| asset.glyph(pair.left).is_some() && asset.glyph(pair.right).is_some()),
        "every kerning pair names two Glyphs of the glyph table"
    );
}

#[test]
fn gpos_pair_adjustment_is_preferred_over_the_kern_table() {
    let vfs = writable_vfs();
    let content = fixture_content(&vfs, "gpos.ttf");

    let asset = zones_processor(32, &[("latin", "U+0020..U+007E")])
        .process(Arc::new(content), &mut dependencies())
        .expect("the font processor cooks the GPOS font");

    let value = asset
        .kern_value(u32::from('A'), u32::from('V'))
        .expect("the font holds the pair A V");
    assert_close(
        value,
        -120.0 / 2048.0,
        "the kerning value in em units against the GPOS value -120/2048, not the kern value -80/2048",
    );
}

#[test]
fn a_cook_reads_the_kerning_pair_of_the_bundled_kern_font() {
    let vfs = writable_vfs();
    save(&vfs, "/content/font.ttf", &font_file("kern.ttf"));
    save(
        &vfs,
        "/declarations/font.lua",
        font_config("font", "content/font.ttf", 32, "U+0041..U+005A").as_bytes(),
    );

    cook(Arc::clone(&vfs)).expect("the tree cooks");

    let font: FontAsset = named(&asset_bytes(&vfs, "/assets/font.asset"), "font");
    assert_close(
        font.kern_value(u32::from('A'), u32::from('V'))
            .expect("the cooked Font Asset holds the pair A V"),
        -80.0 / 2048.0,
        "the cooked kerning value in em units",
    );
}

#[test]
#[ignore = "imports a font of 6005 mapped Glyphs; run with -- --ignored"]
fn a_font_that_maps_more_than_five_thousand_glyphs_stores_no_kerning() {
    let vfs = writable_vfs();
    let content = fixture_content(&vfs, "mapped.ttf");
    let mapped = (0xE000..=0xF76F)
        .filter(|&codepoint| content.glyph_id(codepoint).is_some())
        .count();
    assert!(
        mapped > 5000,
        "the mapped font maps {mapped} extra glyphs, above 5000"
    );
    assert!(
        content.glyph_id(0x41).is_some(),
        "the mapped font still maps U+0041"
    );

    let asset = zones_processor(32, &[("latin", "U+0020..U+007E")])
        .process(Arc::new(content), &mut dependencies())
        .expect("the font processor cooks the Latin zone of the mapped font");

    assert!(
        asset.kern().is_empty(),
        "a font that maps more than 5000 Glyphs carries no kerning pairs"
    );
    assert!(
        asset.kern_value(0x41, 0x56).is_none(),
        "the pair A V of the kern table is not stored"
    );
}

#[test]
fn a_zone_that_holds_no_range_text_fails_with_zone_missing() {
    let vfs = writable_vfs();
    let content = font_content(&vfs);
    let processor = FontProcessor::new(FontSettings {
        size: FontSize::new(32).unwrap(),
        zones: BTreeMap::from([("latin".to_owned(), None)]),
        correct_error: false,
    });

    let error = processor
        .process(Arc::new(content), &mut dependencies())
        .expect_err("a Zone whose value is true holds no range text");

    assert!(
        matches!(&error, AssetProcessingError::ZoneMissing { zone } if zone.as_str() == "latin"),
        "the error names the Zone that holds no range text: {error:?}"
    );
    assert!(
        error.to_string().contains("latin"),
        "the message names the Zone: {error}"
    );
}

#[test]
fn two_font_sources_with_equal_settings_and_zones_share_one_atlas() {
    let vfs = writable_vfs();
    let font = font_fixture();
    save(&vfs, "/content/a.ttf", &font);
    save(&vfs, "/content/b.ttf", &font);
    save(
        &vfs,
        "/declarations/font.lua",
        concat!(
            "  a = { source = \"/content/a.ttf\", cook = Cook.font, size = 32, zones = { latin = \"U+0041..U+005A\" }, correct_error = false },\n",
            "  b = { source = \"/content/b.ttf\", cook = Cook.font, size = 32, zones = { latin = \"U+0041..U+005A\" }, correct_error = false },\n"
        )
        .as_bytes(),
    );

    cook(Arc::clone(&vfs)).expect("the tree cooks");

    let bytes = asset_bytes(&vfs, "/assets/font.asset");
    let file = AssetFile::open(&bytes).expect("the file is a bundle");
    assert_eq!(
        file.len(),
        3,
        "the bundle holds the two Font Assets and the one atlas Image Asset"
    );
    let a_id = file
        .find::<FontAsset>("a")
        .expect("the bundle names a")
        .id();
    let b_id = file
        .find::<FontAsset>("b")
        .expect("the bundle names b")
        .id();
    assert_ne!(a_id, b_id, "two sources give two Font Assets");
    let a: FontAsset = named(&bytes, "a");
    let b: FontAsset = named(&bytes, "b");
    assert_eq!(
        a.atlas(),
        b.atlas(),
        "two Font Assets with equal settings and equal zones share one atlas Image Asset"
    );
}
#[test]
fn the_error_correction_pass_keeps_the_field_consistent_at_a_sharp_corner() {
    // W has two strokes that meet at a sharp corner, the shape that produces a
    // multi-channel interpolation artifact. The median of the three MSDF
    // channels draws the edge, so it must cross the edge at the same places as
    // the true distance channel. Error correction also collapses the three
    // channels of an artifact texel to one value: without the pass the field of
    // U+0057 at size 32 has 229 single channel texels, with it, 248.
    let vfs = writable_vfs();
    save(&vfs, "/content/font.ttf", &font_fixture());
    save(
        &vfs,
        "/declarations/font.lua",
        font_config_with_error("font", "content/font.ttf", 32, "U+0057").as_bytes(),
    );
    cook(Arc::clone(&vfs)).expect("the tree cooks");
    let bytes = asset_bytes(&vfs, "/assets/font.asset");
    let font: FontAsset = named(&bytes, "font");
    let atlas: ImageAsset = resolve(&bytes, font.atlas());
    let texels = page_texels(&atlas);
    let glyph = font.glyph(0x57).expect("the zone maps U+0057");

    let mut single_channel = 0;
    for row in 0..u32::from(glyph.h) {
        let mut median_crosses = false;
        let mut alpha_crosses = false;
        let mut previous = None;
        for column in 0..u32::from(glyph.w) {
            let [red, green, blue, alpha] = texel_at(texels, glyph, column, row);
            let mut channels = [red, green, blue];
            channels.sort_unstable();
            let median = channels[1];
            if red == green && green == blue {
                single_channel += 1;
            }
            if let Some((previous_median, previous_alpha)) = previous {
                median_crosses |= (previous_median < 128) != (median < 128);
                alpha_crosses |= (previous_alpha < 128) != (alpha < 128);
            }
            assert!(
                (i32::from(median) - i32::from(alpha)).abs() <= 64,
                "the median {median} and the true distance {alpha} of U+0057 at column {column} row {row} stay within 64"
            );
            previous = Some((median, alpha));
        }
        assert_eq!(
            median_crosses, alpha_crosses,
            "row {row} of U+0057 has the median crossing at the same places as the true distance"
        );
    }
    assert!(
        single_channel >= 240,
        "the field of U+0057 has {single_channel} single channel texels, at least 240"
    );
}
