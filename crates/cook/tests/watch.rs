// SPDX-License-Identifier: GPL-3.0-or-later

//! The `watch` command: one cook per change of the project, one more cook for a
//! change that arrives during a cook, and the machine-readable form of every
//! event.
//!
//! The seam is the program, so a test asserts the exit code, the standard output
//! and the standard error alone. A watch never ends on its own, so the test stops
//! the program once it has seen what it waits for, and the readiness of the watch
//! is the first cook that the program finishes.

use std::{
    collections::BTreeMap,
    ffi::OsString,
    fs,
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};

use image::{DynamicImage, ImageFormat, RgbaImage};
use serde_json::Value;

/// How long a test waits for the program to do what it watches for.
const DEADLINE: Duration = Duration::from_secs(30);

/// A project in a temporary directory, which the test removes when it ends.
struct Project {
    root: PathBuf,
}

impl Project {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "cook-watch-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("the project directory is created");
        Self { root }
    }

    fn path(&self) -> &Path {
        &self.root
    }

    /// Writes `bytes` into the file `path` of the project.
    fn write(&self, path: &str, bytes: &[u8]) {
        let path = self.root.join(path);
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
    fn image(&self, name: &str, bytes: &[u8]) {
        self.write(&format!("content/{name}.png"), bytes);
    }

    /// The bytes of every file below the Output Tree, by path below the project.
    fn output(&self) -> BTreeMap<String, Vec<u8>> {
        let mut files = BTreeMap::new();
        collect(&self.root.join("assets"), &self.root, &mut files);
        files
    }

    /// The bytes of every Debug Mode Asset of the Output Tree, by path below the
    /// project.
    fn debug_assets(&self) -> BTreeMap<String, Vec<u8>> {
        self.output()
            .into_iter()
            .filter(|(path, _)| {
                let name = path.rsplit('/').next().unwrap_or_default();
                name.len() == 32 && name.bytes().all(|byte| byte.is_ascii_hexdigit())
            })
            .collect()
    }

    /// The number of files below the Output Tree whose name ends in `ending`.
    fn count(&self, ending: &str) -> usize {
        self.output()
            .keys()
            .filter(|path| path.ends_with(ending))
            .count()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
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

/// A 4x4 PNG of the colour `color`.
fn png(color: [u8; 4]) -> Vec<u8> {
    encode(&RgbaImage::from_fn(4, 4, |_, _| image::Rgba(color)))
}

/// A PNG of `size` square pixels of one colour, which a cook takes long enough
/// to pack that a change can land while it runs.
fn large_png(size: u32, color: [u8; 4]) -> Vec<u8> {
    encode(&RgbaImage::from_pixel(size, size, image::Rgba(color)))
}

/// The bytes of `image` as a PNG, which the image importer reads without an
/// external tool.
fn encode(image: &RgbaImage) -> Vec<u8> {
    let mut data = std::io::Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image.clone())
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

/// The Bundle Config that declares the Image Root Assets of `roots`.
fn image_configs(roots: &[(&str, &str)]) -> String {
    let mut text = String::from("version = 1\n");
    for (name, source) in roots {
        text.push_str(&format!(
            "\n[[root]]\nname = \"{name}\"\nsource = \"{source}\"\n\n[root.settings.image]\nmips = false\n"
        ));
    }
    text
}

/// The stream of the program that a line came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stream {
    /// The standard output, which holds the machine-readable form.
    Out,
    /// The standard error, which holds the progress of a human run.
    Err,
}

/// A watch that the test started, whose lines it reads as they arrive.
struct Run {
    /// The program, which the test stops when it ends.
    child: Child,
    /// The lines that the two streams wrote, in the order that they arrived.
    lines: Receiver<(Stream, String)>,
    /// Every line that the test has read so far.
    seen: Vec<(Stream, String)>,
}

impl Run {
    /// Starts a watch of `project` with `args`.
    fn start(project: &Project, args: &[&str]) -> Self {
        let mut full = vec![
            OsString::from("--project"),
            project.path().as_os_str().to_owned(),
        ];
        full.extend(args.iter().map(OsString::from));
        let mut child = Command::new(env!("CARGO_BIN_EXE_cook"))
            .args(full)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the program runs");
        let out = child.stdout.take().expect("the standard output is piped");
        let err = child.stderr.take().expect("the standard error is piped");
        let (sender, lines) = channel();
        reader(Stream::Out, out, sender.clone());
        reader(Stream::Err, err, sender);

        Self {
            child,
            lines,
            seen: Vec::new(),
        }
    }

    /// Waits until `count` lines of `stream` hold `text`, and answers whether
    /// they arrived.
    fn wait_for(&mut self, stream: Stream, text: &str, count: usize) -> bool {
        let deadline = Instant::now() + DEADLINE;
        loop {
            if self.count(stream, text) >= count {
                return true;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            let Ok(line) = self.lines.recv_timeout(left) else {
                return self.count(stream, text) >= count;
            };
            self.seen.push(line);
        }
    }

    /// Waits `window` and keeps every line that arrives while it passes, so that
    /// a test sees a cook that it did not ask for.
    fn settle(&mut self, window: Duration) {
        let deadline = Instant::now() + window;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return;
            }
            match self.lines.recv_timeout(left) {
                Ok(line) => self.seen.push(line),
                Err(_) => return,
            }
        }
    }

    /// Returns the number of lines of `stream` that hold `text`.
    fn count(&self, stream: Stream, text: &str) -> usize {
        self.seen
            .iter()
            .filter(|(written, line)| *written == stream && line.contains(text))
            .count()
    }

    /// Returns every line of `stream`.
    fn lines(&self, stream: Stream) -> Vec<String> {
        self.seen
            .iter()
            .filter(|(written, _)| *written == stream)
            .map(|(_, line)| line.clone())
            .collect()
    }

    /// Returns every line of `stream` as JSON, which the test reads by the field
    /// `event`.
    fn events(&self, stream: Stream) -> Vec<Value> {
        self.lines(stream)
            .iter()
            .map(|line| {
                serde_json::from_str(line).unwrap_or_else(|error| {
                    panic!("the line {line} does not read as JSON: {error}")
                })
            })
            .collect()
    }

    /// Returns the event of `events` that names `event`.
    fn event<'a>(events: &'a [Value], event: &str) -> Option<&'a Value> {
        events
            .iter()
            .find(|value| value["event"] == Value::String(event.to_owned()))
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Reads the lines of `pipe` into `lines` until the program stops writing.
fn reader(stream: Stream, pipe: impl Read + Send + 'static, lines: Sender<(Stream, String)>) {
    thread::spawn(move || {
        let mut reader = BufReader::new(pipe);
        let mut text = String::new();
        loop {
            text.clear();
            match reader.read_line(&mut text) {
                Ok(0) | Err(_) => return,
                Ok(_) => {
                    if lines.send((stream, text.trim_end().to_owned())).is_err() {
                        return;
                    }
                }
            }
        }
    });
}

/// The text that a watch prints when it starts a cook.
const STARTED: &str = "\"event\":\"cook started\"";

/// The text that a watch prints when it finishes a cook.
const FINISHED: &str = "\"event\":\"cook finished\"";

#[test]
fn one_change_to_a_source_gives_exactly_one_cook() {
    let project = Project::new();
    project.image("hero", &png([1, 2, 3, 255]));
    project.config("level1", &image_config("hero", "content/hero.png"));
    let mut run = Run::start(&project, &["watch", "--json", "--debounce-ms", "100"]);
    assert!(
        run.wait_for(Stream::Out, FINISHED, 1),
        "the watch cooks the project when it starts: {:?}",
        run.lines(Stream::Out)
    );
    let before = project.debug_assets();

    project.image("hero", &png([200, 40, 9, 255]));
    assert!(
        run.wait_for(Stream::Out, FINISHED, 2),
        "the watch cooks the project after a change: {:?}",
        run.lines(Stream::Out)
    );
    run.settle(Duration::from_millis(400));

    assert_ne!(
        before,
        project.debug_assets(),
        "the changed source reaches the Output Tree"
    );
    assert_eq!(
        run.count(Stream::Out, STARTED),
        2,
        "one change gives one cook: {:?}",
        run.lines(Stream::Out)
    );
}

#[test]
fn a_change_during_a_cook_gives_exactly_one_more_cook() {
    let project = Project::new();
    let roots: Vec<(&str, &str)> = vec![
        ("hero", "content/hero.png"),
        ("foe", "content/foe.png"),
        ("sky", "content/sky.png"),
        ("rock", "content/rock.png"),
    ];
    for (name, _) in &roots {
        project.image(name, &large_png(1024, [3, 4, 5, 255]));
    }
    project.config("level1", &image_configs(&roots));
    let mut run = Run::start(&project, &["watch", "--json", "--debounce-ms", "100"]);
    assert!(
        run.wait_for(Stream::Out, STARTED, 1),
        "the watch starts a cook when it starts: {:?}",
        run.lines(Stream::Out)
    );

    // The four images of 1024 pixels keep the first cook busy long enough that
    // this change lands while it runs.
    project.image("hero", &png([200, 40, 9, 255]));

    assert!(
        run.wait_for(Stream::Out, FINISHED, 2),
        "the watch cooks the project after a change of the cook: {:?}",
        run.lines(Stream::Out)
    );
    run.settle(Duration::from_millis(400));

    assert_eq!(
        run.count(Stream::Out, STARTED),
        2,
        "a change during a cook queues one more cook and not two: {:?}",
        run.lines(Stream::Out)
    );
}

#[test]
fn a_change_to_a_bundle_config_cooks_the_bundle_of_that_config() {
    let project = Project::new();
    project.image("hero", &png([1, 2, 3, 255]));
    project.image("foe", &png([4, 5, 6, 255]));
    project.config("level1", &image_config("hero", "content/hero.png"));
    let mut run = Run::start(&project, &["watch", "--json", "--debounce-ms", "100"]);
    assert!(
        run.wait_for(Stream::Out, FINISHED, 1),
        "the watch cooks the project when it starts: {:?}",
        run.lines(Stream::Out)
    );
    assert_eq!(
        project.debug_assets().len(),
        1,
        "the Bundle holds the one Member that its config declares"
    );

    project.config(
        "level1",
        &image_configs(&[("hero", "content/hero.png"), ("foe", "content/foe.png")]),
    );

    assert!(
        run.wait_for(Stream::Out, FINISHED, 2),
        "the watch cooks the Bundle of the config that changed: {:?}",
        run.lines(Stream::Out)
    );
    assert_eq!(
        project.debug_assets().len(),
        2,
        "the Bundle holds the Member that the changed config declares"
    );
}

#[test]
fn a_watch_run_writes_no_bundle_file() {
    let project = Project::new();
    project.image("hero", &png([1, 2, 3, 255]));
    project.config("level1", &image_config("hero", "content/hero.png"));
    let mut run = Run::start(&project, &["watch", "--json", "--debounce-ms", "100"]);
    assert!(
        run.wait_for(Stream::Out, FINISHED, 1),
        "the watch cooks the project when it starts: {:?}",
        run.lines(Stream::Out)
    );

    project.image("hero", &png([200, 40, 9, 255]));
    assert!(
        run.wait_for(Stream::Out, FINISHED, 2),
        "the watch cooks the project after a change: {:?}",
        run.lines(Stream::Out)
    );

    assert_eq!(
        project.count(".asset"),
        0,
        "a watch writes no Bundle file: {:?}",
        project.output().keys()
    );
    assert_eq!(
        project.debug_assets().len(),
        1,
        "a watch writes the Debug Bundle of the Bundle that it cooks"
    );
}

#[test]
fn the_debounce_holds_a_burst_of_edits_into_one_cook() {
    let project = Project::new();
    let roots: Vec<(&str, &str)> = vec![
        ("hero", "content/hero.png"),
        ("foe", "content/foe.png"),
        ("sky", "content/sky.png"),
        ("rock", "content/rock.png"),
        ("tree", "content/tree.png"),
    ];
    for (name, _) in &roots {
        project.image(name, &png([1, 2, 3, 255]));
    }
    project.config("level1", &image_configs(&roots));
    let mut run = Run::start(&project, &["watch", "--json", "--debounce-ms", "400"]);
    assert!(
        run.wait_for(Stream::Out, FINISHED, 1),
        "the watch cooks the project when it starts: {:?}",
        run.lines(Stream::Out)
    );

    for (index, (name, _)) in roots.iter().enumerate() {
        project.image(name, &png([10 * index as u8, 40, 9, 255]));
    }

    assert!(
        run.wait_for(Stream::Out, FINISHED, 2),
        "the watch cooks the project after a burst of edits: {:?}",
        run.lines(Stream::Out)
    );
    run.settle(Duration::from_millis(1200));

    assert_eq!(
        run.count(Stream::Out, STARTED),
        2,
        "the debounce holds a burst of edits into one cook: {:?}",
        run.lines(Stream::Out)
    );
}

#[test]
fn the_machine_readable_form_writes_one_object_per_line() {
    let project = Project::new();
    project.image("hero", &png([1, 2, 3, 255]));
    project.config("level1", &image_config("hero", "content/hero.png"));
    project.config("level2", &image_config("foe", "content/foe.png"));
    let mut run = Run::start(&project, &["watch", "--json", "--debounce-ms", "100"]);
    assert!(
        run.wait_for(Stream::Out, FINISHED, 1),
        "the watch cooks the project when it starts: {:?}",
        run.lines(Stream::Out)
    );

    let events = run.events(Stream::Out);
    assert!(
        Run::event(&events, "cook started").is_some(),
        "the watch reports a cook that started: {events:?}"
    );
    let finished =
        Run::event(&events, "cook finished").expect("the watch reports a cook that ended");
    assert_eq!(
        finished["event"], "cook finished",
        "every line holds one event: {finished}"
    );
    let bundle = events
        .iter()
        .find(|event| event["event"] == "bundle finished" && event["output"] == "/assets/level1")
        .unwrap_or_else(|| panic!("the watch reports the Bundle that it cooked: {events:?}"));
    assert_eq!(
        bundle["packed"], 1,
        "a Bundle reports the counts of its Members: {bundle}"
    );
    assert!(
        bundle["current"].is_number(),
        "a Bundle reports the Members that it left in place: {bundle}"
    );
    let failed =
        Run::event(&events, "member failed").expect("the watch reports a Member that failed");
    let id = failed["id"]
        .as_str()
        .expect("a Member that failed reports its Asset Id");
    assert_eq!(
        id.len(),
        32,
        "an Asset Id prints in 32 hex characters: {id}"
    );
    assert!(
        id.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "an Asset Id prints in hex: {id}"
    );
    assert_eq!(
        failed["source"], "/content/foe.png",
        "a Member that failed names its source: {failed}"
    );
    assert!(
        !run.lines(Stream::Err).iter().any(|line| line.contains('{')),
        "the standard error holds no machine-readable line: {:?}",
        run.lines(Stream::Err)
    );
}
