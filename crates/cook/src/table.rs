// SPDX-License-Identifier: GPL-3.0-or-later

//! The flat member table of a Bundle: the view that the retired `bundle-inspect`
//! printed, and that reads the two tables of a Bundle and no payload.

use assets::BundleMember;
use assets::file::Storage;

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

/// Returns the header and the rows of the table of `members`, each column as
/// wide as its widest cell.
///
/// The rows come from the two tables of the form and from no payload, so a
/// Bundle whose payload does not decode still reaches every row of its table.
pub fn lines(members: &[BundleMember]) -> Vec<String> {
    let rows: Vec<[String; COLUMNS]> = members.iter().map(row).collect();
    table(&rows)
}

/// Returns the cells of the row of `member`.
fn row(member: &BundleMember) -> [String; COLUMNS] {
    let storage = member.storage();
    [
        member.name().unwrap_or("-").to_owned(),
        member.id().to_string(),
        member.asset_type().to_string(),
        member.version().to_string(),
        match storage {
            Storage::Stored { .. } => "stored",
            Storage::Zstd { .. } => "zstd",
        }
        .to_owned(),
        storage.stored_size().to_string(),
        storage.uncompressed_size().to_string(),
    ]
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
