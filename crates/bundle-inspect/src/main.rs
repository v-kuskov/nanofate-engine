// SPDX-License-Identifier: GPL-3.0-or-later

//! Prints what a Bundle holds.

use std::{
    error::Error,
    fmt, fs, io,
    path::{Path, PathBuf},
    process::ExitCode,
};

use assets::file::{AssetFile, FORMAT_VERSION, Storage};
use clap::Parser;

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
#[command(name = "bundle-inspect", version, about = "Print what a Bundle holds")]
struct Cli {
    /// Bundle files to report.
    #[arg(value_name = "FILE", required = true, num_args = 1..)]
    files: Vec<PathBuf>,
}

/// The totals of the Bundles that the program reported.
#[derive(Debug, Default)]
struct Totals {
    bundles: u64,
    file: u64,
    stored: u64,
    uncompressed: u64,
}

/// Why a path gave no bytes of a Bundle.
#[derive(Debug)]
enum ReadError {
    /// The path is not a file, so it holds no Bundle.
    NotFile,
    /// The file system refused to give the bytes of the file.
    Io(io::Error),
}

impl fmt::Display for ReadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFile => formatter.write_str("is not a file"),
            Self::Io(error) => write!(formatter, "does not read: {error}"),
        }
    }
}

impl Error for ReadError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::NotFile => None,
            Self::Io(error) => Some(error),
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let mut totals = Totals::default();
    let mut reported = true;
    for path in &cli.files {
        reported &= report(path, &mut totals);
    }

    println!(
        "total  bundles {}  file {}  stored {}  uncompressed {}",
        totals.bundles, totals.file, totals.stored, totals.uncompressed
    );

    if reported {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Prints the table of the Bundle at `path`, or the reason that it reaches no
/// table, and gives `true` when it reached a table.
///
/// The table comes from the two tables of the file and not from its payloads,
/// so a Bundle whose payload does not decode still reaches its table. A Bundle
/// whose tables the reader rejects reaches a line that names the reason, and
/// the run continues, so one broken file does not hide the rest.
fn report(path: &Path, totals: &mut Totals) -> bool {
    let shown = path.display();
    let bytes = match read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            println!("{shown}  {error}");
            println!();
            return false;
        }
    };

    let len = bytes.len() as u64;
    totals.bundles += 1;
    totals.file += len;

    let file = match AssetFile::open(&bytes) {
        Ok(file) => file,
        Err(error) => {
            println!("{shown}  does not open: {error}");
            println!();
            return false;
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
    true
}

/// Gives the bytes of the file at `path`, or the reason that it holds no
/// Bundle.
fn read(path: &Path) -> Result<Vec<u8>, ReadError> {
    let metadata = fs::metadata(path).map_err(ReadError::Io)?;
    if !metadata.is_file() {
        return Err(ReadError::NotFile);
    }
    fs::read(path).map_err(ReadError::Io)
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
