// SPDX-License-Identifier: GPL-3.0-or-later

//! The `watch` command: one cook per change of the project, one more cook for a
//! change that arrives during a cook, and the machine-readable form of every
//! event.
//!
//! The seam is the program, so a test asserts the exit code, the standard output
//! and the standard error alone. A watch never ends on its own, so the test stops
//! the program once it has seen what it waits for, and the readiness of the watch
//! is the first cook that the program finishes.

mod common;

use std::{
    ffi::OsString,
    io::{BufRead, BufReader, Read},
    process::{Child, Command, Stdio},
    sync::mpsc::{Receiver, Sender, channel},
    thread,
    time::{Duration, Instant},
};

use serde_json::Value;

use common::{
    Project, exit_code, image_config, image_configs, line, printed, reported, run, solid_png,
};

/// How long a test waits for the program to do what it watches for.
const DEADLINE: Duration = Duration::from_secs(30);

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
    project.image("hero", &solid_png(4, [1, 2, 3, 255]));
    project.config("level1", &image_config("hero", "content/hero.png"));
    let mut run = Run::start(&project, &["watch", "--json", "--debounce-ms", "100"]);
    assert!(
        run.wait_for(Stream::Out, FINISHED, 1),
        "the watch cooks the project when it starts: {:?}",
        run.lines(Stream::Out)
    );
    let before = project.debug_assets();

    project.image("hero", &solid_png(4, [200, 40, 9, 255]));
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
        project.image(name, &solid_png(1024, [3, 4, 5, 255]));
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
    project.image("hero", &solid_png(4, [200, 40, 9, 255]));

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
fn a_change_to_the_asset_script_cooks_the_bundle_that_it_declares() {
    let project = Project::new();
    project.image("hero", &solid_png(4, [1, 2, 3, 255]));
    project.image("foe", &solid_png(4, [4, 5, 6, 255]));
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
        "the Bundle holds the one Member that its script declares"
    );

    project.config(
        "level1",
        &image_configs(&[("hero", "content/hero.png"), ("foe", "content/foe.png")]),
    );

    assert!(
        run.wait_for(Stream::Out, FINISHED, 2),
        "the watch cooks the Bundle of the script that changed: {:?}",
        run.lines(Stream::Out)
    );
    assert_eq!(
        project.debug_assets().len(),
        2,
        "the Bundle holds the Member that the changed script declares"
    );
}

#[test]
fn a_watch_run_rereads_the_asset_script() {
    let project = Project::new();
    project.image("hero", &solid_png(4, [1, 2, 3, 255]));
    project.image("foe", &solid_png(4, [4, 5, 6, 255]));
    project.write(
        "assets.lua",
        br#"
build("level1", {
  hero = { source = "/content/hero.png", cook = Cook.image, purpose = "texture", mips = false, compression = false },
})
"#,
    );
    let mut run = Run::start(&project, &["watch", "--json", "--debounce-ms", "100"]);
    assert!(
        run.wait_for(Stream::Out, FINISHED, 1),
        "the watch cooks the Asset Script when it starts: {:?}",
        run.lines(Stream::Out)
    );
    assert_eq!(
        project.debug_assets().len(),
        1,
        "the Bundle holds the Root Asset that the Asset Script declares"
    );

    project.write(
        "assets.lua",
        br#"
build("level1", {
  hero = { source = "/content/hero.png", cook = Cook.image, purpose = "texture", mips = false, compression = false },
  foe = { source = "/content/foe.png", cook = Cook.image, purpose = "texture", mips = false, compression = false },
})
"#,
    );

    assert!(
        run.wait_for(Stream::Out, FINISHED, 2),
        "the watch cooks again after the Asset Script changes: {:?}",
        run.lines(Stream::Out)
    );
    assert_eq!(
        project.debug_assets().len(),
        2,
        "the Bundle holds the Root Asset that the changed Asset Script declares"
    );
}

#[test]
fn a_watch_run_uses_the_script_parameter() {
    let project = Project::new();
    project.image("hero", &solid_png(4, [1, 2, 3, 255]));
    project.image("foe", &solid_png(4, [4, 5, 6, 255]));
    project.write(
        "assets.lua",
        br#"
build("level1", {
  hero = { source = "/content/hero.png", cook = Cook.image, purpose = "texture", mips = false, compression = false },
})
"#,
    );
    project.write(
        "alternate.lua",
        br#"
build("level1", {
  hero = { source = "/content/hero.png", cook = Cook.image, purpose = "texture", mips = false, compression = false },
  foe = { source = "/content/foe.png", cook = Cook.image, purpose = "texture", mips = false, compression = false },
})
"#,
    );
    let mut run = Run::start(
        &project,
        &[
            "watch",
            "--json",
            "--debounce-ms",
            "100",
            "--script",
            "alternate.lua",
        ],
    );
    assert!(
        run.wait_for(Stream::Out, FINISHED, 1),
        "the watch cooks the named Asset Script when it starts: {:?}",
        run.lines(Stream::Out)
    );

    assert_eq!(
        project.debug_assets().len(),
        2,
        "the Bundle holds the Root Asset that the named Asset Script declares"
    );
}

#[test]
fn a_watch_run_sets_debug_true_for_the_asset_script() {
    let project = Project::new();
    project.image("hero", &solid_png(4, [1, 2, 3, 255]));
    project.write(
        "assets.lua",
        br#"
build("level1", {
  hero = { source = "/content/hero.png", cook = Cook.image, purpose = "texture", mips = false, compression = DEBUG },
})
"#,
    );
    let mut watch = Run::start(&project, &["watch", "--json", "--debounce-ms", "100"]);
    assert!(
        watch.wait_for(Stream::Out, FINISHED, 1),
        "the watch cooks the Asset Script when it starts: {:?}",
        watch.lines(Stream::Out)
    );
    drop(watch);

    let output = run(
        &project,
        &["inspect", "--debug", "--asset", "hero", "level1"],
    );
    assert_eq!(
        exit_code(&output),
        0,
        "the Debug inspection succeeds:\n{}",
        reported(&output)
    );
    let text = printed(&output);
    let format = line(&text, "  format  ");
    assert!(
        format.contains("BC7"),
        "DEBUG is true under Watch, so the derived compression is true: {format}"
    );
    let settings = line(&text, "settings  /assets.lua");
    assert!(
        settings.contains("compression=true"),
        "the Watch plan derives compression true from DEBUG: {settings}"
    );
}

#[test]
fn a_watch_run_writes_no_bundle_file() {
    let project = Project::new();
    project.image("hero", &solid_png(4, [1, 2, 3, 255]));
    project.config("level1", &image_config("hero", "content/hero.png"));
    let mut run = Run::start(&project, &["watch", "--json", "--debounce-ms", "100"]);
    assert!(
        run.wait_for(Stream::Out, FINISHED, 1),
        "the watch cooks the project when it starts: {:?}",
        run.lines(Stream::Out)
    );

    project.image("hero", &solid_png(4, [200, 40, 9, 255]));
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
        project.image(name, &solid_png(4, [1, 2, 3, 255]));
    }
    project.config("level1", &image_configs(&roots));
    let mut run = Run::start(&project, &["watch", "--json", "--debounce-ms", "400"]);
    assert!(
        run.wait_for(Stream::Out, FINISHED, 1),
        "the watch cooks the project when it starts: {:?}",
        run.lines(Stream::Out)
    );

    for (index, (name, _)) in roots.iter().enumerate() {
        project.image(name, &solid_png(4, [10 * index as u8, 40, 9, 255]));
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
    project.image("hero", &solid_png(4, [1, 2, 3, 255]));
    project.write("content/foe.png", b"this is no image");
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
    assert!(
        bundle["members"].is_number(),
        "a Bundle reports the number of Members that it holds: {bundle}"
    );
    let bundle_at = bundle["at_ms"]
        .as_u64()
        .expect("a Bundle reports when it finished: {bundle}");
    let bundle_took = bundle["duration_ms"]
        .as_u64()
        .expect("a Bundle reports how long it took: {bundle}");
    assert!(
        bundle_took <= bundle_at,
        "a Bundle takes no longer than the moment it finished: {bundle}"
    );
    let cook_at = finished["at_ms"]
        .as_u64()
        .expect("a cook reports when it finished: {finished}");
    assert!(
        bundle_at <= cook_at,
        "a Bundle finishes before the cook finishes: {bundle} against {finished}"
    );
    assert!(
        finished["duration_ms"].is_number(),
        "a cook reports how long it took: {finished}"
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
        failed["at_ms"].is_number(),
        "a Member that failed reports when it failed: {failed}"
    );
    assert!(
        !run.lines(Stream::Err).iter().any(|line| line.contains('{')),
        "the standard error holds no machine-readable line: {:?}",
        run.lines(Stream::Err)
    );
}
