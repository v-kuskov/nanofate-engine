// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs an external tool over its standard streams.

use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::process::{Command, Stdio};
use std::thread;

/// What one external tool wrote to its standard streams.
pub(crate) struct Outcome {
    /// The bytes the tool wrote to standard output.
    pub stdout: Vec<u8>,
    /// The bytes the tool wrote to standard error.
    pub stderr: Vec<u8>,
    /// Whether the tool read every input byte and exited with success.
    pub success: bool,
}

/// Runs `program` with `arguments` and writes `input` to its standard input.
///
/// A separate thread writes the input to the tool. The tool therefore reads its
/// input while it writes its output, so a large input cannot deadlock against a
/// full output pipe.
///
/// Returns `None` when the program does not start or does not run to
/// completion.
pub(crate) fn run(program: &OsStr, arguments: &[OsString], input: &[u8]) -> Option<Outcome> {
    let mut child = Command::new(program)
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;

    let mut stdin = child
        .stdin
        .take()
        .expect("the child standard input is piped");

    thread::scope(|scope| {
        let writer = scope.spawn(move || stdin.write_all(input));
        let output = child.wait_with_output().ok()?;
        let written = writer
            .join()
            .expect("the writer thread does not panic")
            .is_ok();

        Some(Outcome {
            stdout: output.stdout,
            stderr: output.stderr,
            success: output.status.success() && written,
        })
    })
}

#[cfg(test)]
mod tests {
    use std::ffi::{OsStr, OsString};

    use super::run;

    /// Returns an input large enough to fill the output pipe of the tool.
    fn large_input() -> Vec<u8> {
        (0..512 * 1024)
            .map(|index| b'A' + (index % 26) as u8)
            .collect()
    }

    /// Returns a program that copies its standard input to its standard output.
    #[cfg(windows)]
    fn echo() -> (OsString, Vec<OsString>) {
        (
            OsString::from("powershell.exe"),
            [
                "-NoProfile",
                "-Command",
                "[Console]::OpenStandardInput().CopyTo([Console]::OpenStandardOutput())",
            ]
            .map(OsString::from)
            .to_vec(),
        )
    }

    /// Returns a program that copies its standard input to its standard output.
    #[cfg(unix)]
    fn echo() -> (OsString, Vec<OsString>) {
        (OsString::from("cat"), Vec::new())
    }

    /// Returns a program that writes "rejected" to its standard error and fails.
    #[cfg(windows)]
    fn reject() -> (OsString, Vec<OsString>) {
        (
            OsString::from("powershell.exe"),
            [
                "-NoProfile",
                "-Command",
                "[Console]::Error.Write('rejected'); exit 3",
            ]
            .map(OsString::from)
            .to_vec(),
        )
    }

    /// Returns a program that writes "rejected" to its standard error and fails.
    #[cfg(unix)]
    fn reject() -> (OsString, Vec<OsString>) {
        (
            OsString::from("sh"),
            ["-c", "printf rejected >&2; exit 3"]
                .map(OsString::from)
                .to_vec(),
        )
    }

    #[test]
    fn a_tool_that_does_not_start_reports_no_outcome() {
        let outcome = run(
            OsStr::new("an-assets-pipeline-tool-that-is-not-installed"),
            &[],
            b"the input",
        );

        assert!(outcome.is_none());
    }

    #[test]
    fn a_tool_reports_its_standard_output() {
        let (program, arguments) = echo();

        let outcome = run(&program, &arguments, b"the input").expect("the tool starts");

        assert!(outcome.success);
        assert_eq!(outcome.stdout, b"the input");
        assert!(outcome.stderr.is_empty());
    }

    #[test]
    fn a_failing_tool_reports_the_failure_and_its_standard_error() {
        let (program, arguments) = reject();

        let outcome = run(&program, &arguments, b"the input").expect("the tool starts");

        assert!(!outcome.success);
        assert!(String::from_utf8_lossy(&outcome.stderr).contains("rejected"));
    }

    #[test]
    fn a_large_input_does_not_deadlock() {
        let input = large_input();
        let (program, arguments) = echo();

        let outcome = run(&program, &arguments, &input).expect("the tool starts");

        assert!(outcome.success);
        assert_eq!(outcome.stdout, input);
    }
}
