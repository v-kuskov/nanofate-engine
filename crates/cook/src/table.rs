// SPDX-License-Identifier: GPL-3.0-or-later

//! The flat member table of a Bundle: the view that the retired `bundle-inspect`
//! printed, and that reads the two tables of a Bundle and no payload.

use assets_pipeline::processor::ProcessorRegistry;

use crate::inspect::Row;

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

/// Returns the header and the rows of the table of `rows`, each column as wide
/// as its widest cell.
///
/// The rows come from the two tables of the form and from no payload, so a
/// Bundle whose payload does not decode still reaches every row of its table.
pub fn lines(rows: &[Row], registry: &ProcessorRegistry) -> Vec<String> {
    let cells: Vec<[String; COLUMNS]> = rows.iter().map(|row| cells(row, registry)).collect();
    table(&cells)
}

/// Returns the cells of the row of `row`.
fn cells(row: &Row, registry: &ProcessorRegistry) -> [String; COLUMNS] {
    let member = row
        .member()
        .expect("a table row names a Member of the artifact");
    [
        member
            .name()
            .map_or_else(|| String::from("-"), String::from),
        String::from(row.id()),
        registry
            .type_of(member.asset_type())
            .map_or_else(|| member.asset_type().to_string(), String::from),
        member.version().to_string(),
        String::from(member.storage()),
        member.stored().to_string(),
        member.uncompressed().to_string(),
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
