// SPDX-License-Identifier: GPL-3.0-or-later

//! The cook program: the Bundles that it writes for the project that it is given.

use std::{
    collections::BTreeMap,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

use assets::ImageAsset;
use assets::file::AssetFile;
use image::{DynamicImage, ImageFormat, RgbaImage};

/// A directory that a test fills, and that it removes when it ends.
struct Scratch {
    path: PathBuf,
}

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "cook-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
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

/// A project in a temporary directory, which the test removes when it ends.
struct Project {
    root: Scratch,
}

impl Project {
    fn new() -> Self {
        Self {
            root: Scratch::new(),
        }
    }

    fn path(&self) -> &Path {
        self.root.path()
    }

    /// Writes `bytes` into the file `path` of the project.
    fn write(&self, path: &str, bytes: &[u8]) {
        let path = self.path().join(path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("the directory of the file is created");
        }
        fs::write(&path, bytes).expect("the file is written");
    }

    /// Writes the Bundle Config of the Bundle Name `name`.
    fn config(&self, name: &str, text: &str) {
        self.write(&format!("bundles/{name}.toml"), text.as_bytes());
    }

    /// Writes the PNG image `name` into the content directory.
    fn image(&self, name: &str) {
        self.write(&format!("content/{name}.png"), &png());
    }

    /// Removes the file `path` of the project.
    fn remove(&self, path: &str) {
        fs::remove_file(self.path().join(path)).expect("the file is removed");
    }

    /// The bytes of the file `path` of the project.
    fn read(&self, path: &str) -> Vec<u8> {
        fs::read(self.path().join(path))
            .unwrap_or_else(|error| panic!("{path} does not read: {error}"))
    }

    /// Whether the project holds the file `path`.
    fn holds(&self, path: &str) -> bool {
        self.path().join(path).is_file()
    }

    /// The bytes of every file below the Output Tree, by path below the project.
    fn output(&self) -> BTreeMap<String, Vec<u8>> {
        let mut files = BTreeMap::new();
        collect(&self.path().join("assets"), self.path(), &mut files);
        files
    }
}

/// Collects every file below `directory` into `files`, keyed by its path below
/// `root`.
fn collect(directory: &Path, root: &Path, files: &mut BTreeMap<String, Vec<u8>>) {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) => {
            assert_eq!(
                error.kind(),
                std::io::ErrorKind::NotFound,
                "the Output Tree lists: {error}"
            );
            return;
        }
    };

    for entry in entries {
        let path = entry.expect("the directory lists").path();
        if path.is_dir() {
            collect(&path, root, files);
        } else {
            let key = path
                .strip_prefix(root)
                .expect("the file lies below the project")
                .to_string_lossy()
                .replace('\\', "/");
            files.insert(key, fs::read(&path).expect("the file reads"));
        }
    }
}

/// A 4x4 PNG, which the image importer reads without an external tool.
fn png() -> Vec<u8> {
    let image = RgbaImage::from_fn(4, 4, |x, y| {
        image::Rgba([(x * 64) as u8, (y * 64) as u8, 7, 255])
    });
    let mut data = std::io::Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image)
        .write_to(&mut data, ImageFormat::Png)
        .expect("the image writes as a PNG");
    data.into_inner()
}

/// A 2x2 PNG of one colour.
fn colored_png(color: [u8; 4]) -> Vec<u8> {
    let image = RgbaImage::from_fn(2, 2, |_, _| image::Rgba(color));
    let mut data = std::io::Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image)
        .write_to(&mut data, ImageFormat::Png)
        .expect("the image writes as a PNG");
    data.into_inner()
}

/// The Bundle Config that declares one Image Root Asset of `source`.
fn image_config(name: &str, source: &str) -> String {
    format!(
        "version = 1\n\n[[root]]\nname = \"{name}\"\nsource = \"{source}\"\n\n[root.settings.image]\nmips = false\n"
    )
}

/// Runs the program on the project `project` with `args`.
fn run(project: &Project, args: &[&str]) -> Output {
    let mut full = vec![
        OsString::from("--project"),
        project.path().as_os_str().to_owned(),
    ];
    full.extend(args.iter().map(OsString::from));
    run_in(
        &std::env::current_dir().expect("the working directory holds"),
        &full,
    )
}

/// Runs the program with `directory` as the working directory.
fn run_in(directory: &Path, args: &[OsString]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_cook"))
        .current_dir(directory)
        .args(args)
        .output()
        .expect("the program runs")
}

/// The exit code of the run.
fn exit_code(output: &Output) -> i32 {
    output.status.code().expect("the program ends with a code")
}

/// The text that the program printed on its standard output.
fn printed(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("the program prints text")
}

/// The text that the program printed on its standard error.
fn reported(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("the program prints text")
}

/// The Image Asset that the Bundle of `path` holds under `name`.
fn image_of(project: &Project, path: &str, name: &str) -> ImageAsset {
    let bytes = project.read(path);
    let file = AssetFile::open(&bytes).expect("the file is a Bundle");
    let reference = file
        .find(name)
        .unwrap_or_else(|| panic!("the Bundle holds an asset named {name}"));
    file.load(reference).expect("the asset decodes")
}

#[test]
fn a_run_without_a_name_and_without_all_is_a_usage_error() {
    let project = Project::new();
    project.image("hero");
    project.config("level1/hero", &image_config("hero", "content/hero.png"));

    let output = run(&project, &[]);

    assert_eq!(
        exit_code(&output),
        2,
        "a run that names no Bundle is a usage error:\n{}",
        reported(&output)
    );
    assert!(
        reported(&output).contains("Usage"),
        "the program prints how it is used: {}",
        reported(&output)
    );
    assert!(
        project.output().is_empty(),
        "a usage error cooks nothing: {:?}",
        project.output().keys()
    );
}

#[test]
fn a_name_that_no_config_answers_is_refused_before_any_work() {
    let project = Project::new();
    project.image("hero");
    project.config("level1/hero", &image_config("hero", "content/hero.png"));
    let cooked = run(&project, &["--all"]);
    assert_eq!(
        exit_code(&cooked),
        0,
        "the project cooks:\n{}",
        reported(&cooked)
    );

    project.write("content/hero.png", &colored_png([1, 2, 3, 255]));
    project.write("assets/stray.asset", b"a file that no config names");
    let before = project.output();

    let output = run(&project, &["level1/ghost"]);

    assert_eq!(
        exit_code(&output),
        2,
        "a name that no config answers is a usage error:\n{}",
        reported(&output)
    );
    assert!(
        reported(&output).contains("level1/ghost"),
        "the refusal names the Bundle Name: {}",
        reported(&output)
    );
    let after = project.output();
    assert!(
        after.keys().eq(before.keys()),
        "a name that no config answers sweeps nothing: {:?} against {:?}",
        after.keys(),
        before.keys()
    );
    assert!(
        after.get("assets/level1/hero.asset") == before.get("assets/level1/hero.asset"),
        "a name that no config answers cooks nothing"
    );
}

#[test]
fn a_name_that_is_not_a_virtual_path_is_a_usage_error() {
    let project = Project::new();
    project.image("hero");
    project.config("level1/hero", &image_config("hero", "content/hero.png"));

    let output = run(&project, &["Level1/Hero"]);

    assert_eq!(
        exit_code(&output),
        2,
        "a name that is not a virtual path is a usage error:\n{}",
        reported(&output)
    );
    assert!(
        reported(&output).contains("Level1/Hero"),
        "the refusal names the Bundle Name: {}",
        reported(&output)
    );
    assert!(
        project.output().is_empty(),
        "a name that is not a virtual path cooks nothing: {:?}",
        project.output().keys()
    );
}

#[test]
fn a_named_cook_leaves_an_unnamed_bundle_intact() {
    let project = Project::new();
    project.image("hero");
    project.image("foe");
    project.config("level1/hero", &image_config("hero", "content/hero.png"));
    project.config("level1/foe", &image_config("foe", "content/foe.png"));
    let cooked = run(&project, &["--all"]);
    assert_eq!(
        exit_code(&cooked),
        0,
        "the project cooks:\n{}",
        reported(&cooked)
    );
    assert!(
        project.holds("assets/level1/hero.asset") && project.holds("assets/level1/foe.asset"),
        "a cook of every Bundle writes the Bundle of every config: {:?}",
        project.output().keys()
    );
    let before = project.output();

    project.write("content/hero.png", &colored_png([4, 5, 6, 255]));
    project.write("content/foe.png", &colored_png([9, 8, 7, 255]));
    let output = run(&project, &["level1/hero"]);

    assert_eq!(
        exit_code(&output),
        0,
        "the named Bundle cooks:\n{}",
        reported(&output)
    );
    let after = project.output();
    assert!(
        after.get("assets/level1/hero.asset") != before.get("assets/level1/hero.asset"),
        "a named cook writes the Bundle of the config that it names"
    );
    assert!(
        after.get("assets/level1/foe.asset") == before.get("assets/level1/foe.asset"),
        "a named cook leaves the Bundle that it does not name intact"
    );
    assert!(
        after.keys().eq(before.keys()),
        "a named cook leaves every other file of the Output Tree in place: {:?} against {:?}",
        after.keys(),
        before.keys()
    );
}

#[test]
fn cooks_the_bundle_of_the_name_that_it_is_given() {
    let project = Project::new();
    project.image("hero");
    project.config("level1/hero", &image_config("hero", "content/hero.png"));

    let output = run(&project, &["level1/hero"]);

    assert_eq!(
        exit_code(&output),
        0,
        "the cook of a Bundle that reads succeeds:\n{}",
        reported(&output)
    );
    assert!(
        printed(&output).is_empty(),
        "a cook writes no progress line to stdout: {}",
        printed(&output)
    );
    assert!(
        reported(&output).contains("assets/level1/hero.asset"),
        "the progress of the cook names the Bundle that it wrote: {}",
        reported(&output)
    );

    let image = image_of(&project, "assets/level1/hero.asset", "hero");
    assert_eq!(
        image.mip_count(),
        1,
        "the Bundle holds the image that its config declares"
    );
}

#[test]
fn cooks_every_bundle_of_the_project() {
    let project = Project::new();
    project.image("hero");
    project.image("foe");
    project.image("sky");
    project.config("level1/hero", &image_config("hero", "content/hero.png"));
    project.config("level1/foe", &image_config("foe", "content/foe.png"));
    project.config("sky", &image_config("sky", "content/sky.png"));

    let output = run(&project, &["--all"]);

    assert_eq!(
        exit_code(&output),
        0,
        "a cook of every Bundle succeeds:\n{}",
        reported(&output)
    );
    for name in ["level1/hero", "level1/foe", "sky"] {
        let image = image_of(
            &project,
            &format!("assets/{name}.asset"),
            name.rsplit('/').next().expect("the name holds a part"),
        );
        assert_eq!(
            image.mip_count(),
            1,
            "a cook of every Bundle writes the Bundle of {name}"
        );
    }
    assert!(
        project.holds("assets/level1/hero.asset"),
        "the Bundle of a nested config keeps the directory of its config: {:?}",
        project.output().keys()
    );
}

#[test]
fn a_cook_with_one_worker_writes_the_bundle_of_the_name() {
    let project = Project::new();
    project.image("hero");
    project.image("foe");
    project.config("level1/hero", &image_config("hero", "content/hero.png"));
    project.config("level1/foe", &image_config("foe", "content/foe.png"));

    let output = run(&project, &["--workers", "1", "level1/hero"]);

    assert_eq!(
        exit_code(&output),
        0,
        "a cook on one Worker succeeds:\n{}",
        reported(&output)
    );
    let image = image_of(&project, "assets/level1/hero.asset", "hero");
    assert_eq!(
        image.mip_count(),
        1,
        "a cook on one Worker writes the Bundle of the name"
    );
}

#[test]
fn a_debug_cook_writes_a_debug_bundle_and_leaves_the_bundle_file_in_place() {
    let project = Project::new();
    project.image("hero");
    project.config("level1/hero", &image_config("hero", "content/hero.png"));
    let cooked = run(&project, &["--all"]);
    assert_eq!(
        exit_code(&cooked),
        0,
        "the project cooks:\n{}",
        reported(&cooked)
    );
    let before = project.read("assets/level1/hero.asset");

    let output = run(&project, &["--debug", "level1/hero"]);

    assert_eq!(
        exit_code(&output),
        0,
        "the Debug cook succeeds:\n{}",
        reported(&output)
    );
    assert!(
        project.read("assets/level1/hero.asset") == before,
        "a Debug cook leaves the Bundle file in place"
    );
    let index = project.read("assets/level1/hero/index.toml");
    let index = String::from_utf8(index).expect("the Name Index is text");
    assert!(
        index.contains("hero"),
        "the Debug Bundle names its Root Asset: {index}"
    );
    let assets = project
        .output()
        .into_keys()
        .filter(|path| {
            path.starts_with("assets/level1/hero/")
                && !path.ends_with("index.toml")
                && !path.ends_with("bundle.db")
        })
        .count();
    assert_eq!(
        assets, 1,
        "a Debug cook writes one Debug Mode Asset for the one Member of the Bundle"
    );
}

#[test]
fn a_bundle_that_fails_to_cook_exits_one_and_keeps_the_file_of_the_earlier_cook() {
    let project = Project::new();
    project.image("hero");
    project.image("foe");
    project.config("level1/hero", &image_config("hero", "content/hero.png"));
    project.config("level1/foe", &image_config("foe", "content/foe.png"));
    let cooked = run(&project, &["--all"]);
    assert_eq!(
        exit_code(&cooked),
        0,
        "the project cooks:\n{}",
        reported(&cooked)
    );
    let before = project.read("assets/level1/foe.asset");

    project.remove("content/foe.png");
    let output = run(&project, &["level1/foe"]);

    assert_eq!(
        exit_code(&output),
        1,
        "a Bundle that does not cook is a failed cook:\n{}",
        reported(&output)
    );
    assert!(
        reported(&output).contains("content/foe.png"),
        "the failure names the source that does not read: {}",
        reported(&output)
    );
    assert!(
        project.read("assets/level1/foe.asset") == before,
        "a cook that fails keeps the file of the earlier cook"
    );
}

#[test]
fn cooks_the_project_of_the_current_directory_by_default() {
    let project = Project::new();
    project.image("hero");
    project.config("level1/hero", &image_config("hero", "content/hero.png"));

    let output = run_in(project.path(), &[OsString::from("--all")]);

    assert_eq!(
        exit_code(&output),
        0,
        "a cook without a project cooks the current directory:\n{}",
        reported(&output)
    );
    assert!(
        project.holds("assets/level1/hero.asset"),
        "the cook writes into the project of the current directory: {:?}",
        project.output().keys()
    );
}

#[test]
fn the_project_flag_selects_the_project_from_any_directory() {
    let project = Project::new();
    project.image("hero");
    project.config("level1/hero", &image_config("hero", "content/hero.png"));
    let elsewhere = Scratch::new();

    let output = run_in(
        elsewhere.path(),
        &[
            OsString::from("--project"),
            project.path().as_os_str().to_owned(),
            OsString::from("--all"),
        ],
    );

    assert_eq!(
        exit_code(&output),
        0,
        "a cook of a project that the command line names succeeds:\n{}",
        reported(&output)
    );
    assert!(
        project.holds("assets/level1/hero.asset"),
        "the cook writes into the project that it is given: {:?}",
        project.output().keys()
    );
}
