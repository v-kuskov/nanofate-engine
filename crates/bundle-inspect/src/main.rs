//! Prints what a directory of Bundles holds.

use std::{io, path::PathBuf, process::ExitCode};

use assets::file::{AssetFile, EXTENSION, FORMAT_VERSION, Storage};
use clap::Parser;
use vfs::{Mount, Vfs, VfsPath};

/// Point that serves the directory that the program walks.
const MOUNT: &str = "/bundles";

/// Columns of a member table.
const COLUMNS: usize = 7;

/// Header of a member table.
const HEADER: [&str; COLUMNS] = [
    "name",
    "asset id",
    "asset type",
    "version",
    "storage",
    "stored",
    "uncompressed",
];

#[derive(Debug, Parser)]
#[command(
    name = "bundle-inspect",
    version,
    about = "Print what a directory of Bundles holds"
)]
struct Cli {
    /// Directory that holds the Bundles.
    directory: PathBuf,
}

/// The totals of a walk over a directory of Bundles.
#[derive(Debug, Default)]
struct Totals {
    bundles: u64,
    file: u64,
    stored: u64,
    uncompressed: u64,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("bundle-inspect: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    let mut builder = Vfs::builder("dcrawl", "bundle-inspect")?;
    builder.mount(Mount::dir(MOUNT, &cli.directory)?);
    let vfs = builder.build();

    let mut totals = Totals::default();
    for path in bundles(&vfs, &VfsPath::new(MOUNT)?)? {
        print_bundle(&path, &vfs.load(&path)?, &mut totals);
    }

    println!(
        "total  bundles {}  file {}  stored {}  uncompressed {}",
        totals.bundles, totals.file, totals.stored, totals.uncompressed
    );
    Ok(())
}

/// Gives every file of the extension of a Bundle below `root`, in the order of
/// their paths.
fn bundles(vfs: &Vfs, root: &VfsPath) -> io::Result<Vec<VfsPath>> {
    let suffix = format!(".{EXTENSION}");
    let mut found = Vec::new();
    let mut pending = vec![root.clone()];
    while let Some(directory) = pending.pop() {
        for entry in vfs.read_dir(&directory)? {
            let path = VfsPath::new(format!("{directory}/{}", entry.name))?;
            if entry.is_dir {
                pending.push(path);
            } else if entry.name.ends_with(&suffix) {
                found.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Prints the table of the Bundle that `bytes` hold, and adds it to `totals`.
///
/// The table comes from the two tables of the file and not from its payloads,
/// so a Bundle whose payload does not decode still reaches its table. A Bundle
/// whose tables the reader rejects reaches a line that names the reason, and
/// the walk continues, so one broken file does not hide the rest.
fn print_bundle(path: &VfsPath, bytes: &[u8], totals: &mut Totals) {
    let shown = shown(path);
    let len = bytes.len() as u64;
    totals.bundles += 1;
    totals.file += len;

    let file = match AssetFile::open(bytes) {
        Ok(file) => file,
        Err(error) => {
            println!("{shown}  does not open: {error}");
            println!();
            return;
        }
    };

    let mut rows = Vec::with_capacity(file.len());
    let mut stored = 0;
    let mut uncompressed = 0;
    for member in file.members() {
        let storage = member.storage();
        stored += storage.stored_size();
        uncompressed += storage.uncompressed_size();
        rows.push([
            member.name().unwrap_or("-").to_owned(),
            member.id().to_string(),
            member.asset_type().to_string(),
            member.type_version().to_string(),
            match storage {
                Storage::Stored { .. } => "stored",
                Storage::Zstd { .. } => "zstd",
            }
            .to_owned(),
            storage.stored_size().to_string(),
            storage.uncompressed_size().to_string(),
        ]);
    }
    totals.stored += stored;
    totals.uncompressed += uncompressed;

    println!(
        "{shown}  format {FORMAT_VERSION}  members {}  file {len}  stored {stored}  uncompressed {uncompressed}",
        file.len()
    );
    for line in table(&rows) {
        println!("  {line}");
    }
    println!();
}

/// Gives the header and the rows of a table, each column as wide as its widest
/// cell.
fn table(rows: &[[String; COLUMNS]]) -> Vec<String> {
    let mut widths = HEADER.map(str::len);
    for row in rows {
        for (index, cell) in row.iter().enumerate() {
            widths[index] = widths[index].max(cell.len());
        }
    }

    let mut lines = Vec::with_capacity(rows.len() + 1);
    lines.push(join(&HEADER.map(str::to_owned), &widths));
    for row in rows {
        lines.push(join(row, &widths));
    }
    lines
}

/// Joins the cells of one row, each but the last padded to the width of its
/// column.
fn join(cells: &[String; COLUMNS], widths: &[usize; COLUMNS]) -> String {
    let mut line = String::new();
    for (index, cell) in cells.iter().enumerate() {
        if index > 0 {
            line.push_str("  ");
        }
        line.push_str(cell);
        if index + 1 < COLUMNS {
            for _ in cell.len()..widths[index] {
                line.push(' ');
            }
        }
    }
    line
}

/// Gives the path of `path` below the directory that the program walks.
fn shown(path: &VfsPath) -> &str {
    path.as_str()
        .strip_prefix(MOUNT)
        .and_then(|rest| rest.strip_prefix('/'))
        .unwrap_or(path.as_str())
}
