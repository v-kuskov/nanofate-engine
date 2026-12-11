// SPDX-License-Identifier: GPL-3.0-or-later

//! The names the content gives to authored and generated entries.

use std::collections::HashSet;

use vfs::VfsPath;

/// Returns the file name of `path` without its directory and its extension.
#[must_use]
pub fn file_stem(path: &VfsPath) -> &str {
    let name = path
        .rsplit_once('/')
        .map_or(path.as_str(), |(_, name)| name);
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}

/// Returns the name of the node at `index`: `source` when it is non-empty,
/// `{stem}_{index}` otherwise.
#[must_use]
pub fn node_name(stem: &str, index: usize, source: Option<&str>) -> String {
    authored_or(source, || format!("{stem}_{index}"))
}

/// Returns the name of the material at `index`: `source` when it is non-empty,
/// `{stem}_material_{index}` otherwise.
#[must_use]
pub fn material_name(stem: &str, index: usize, source: Option<&str>) -> String {
    authored_or(source, || format!("{stem}_material_{index}"))
}

/// Returns the name of the image at `index`: `source` when it is non-empty,
/// `{stem}_image_{index}` otherwise.
#[must_use]
pub fn image_name(stem: &str, index: usize, source: Option<&str>) -> String {
    authored_or(source, || format!("{stem}_image_{index}"))
}

/// Returns the name of the default material of the content read from `stem`.
#[must_use]
pub fn default_material_name(stem: &str) -> String {
    format!("{stem}_material_default")
}

/// Collects the authored names of `names` that are not empty.
#[must_use]
pub fn taken<'a>(names: impl Iterator<Item = Option<&'a str>>) -> HashSet<String> {
    names
        .flatten()
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Returns `base`, or `base_{n}` for the smallest `n` that is not taken, and
/// records the result in `taken`.
pub fn unique(base: String, taken: &mut HashSet<String>) -> String {
    if taken.insert(base.clone()) {
        return base;
    }
    let mut suffix = 1u32;
    loop {
        let candidate = format!("{base}_{suffix}");
        if taken.insert(candidate.clone()) {
            return candidate;
        }
        suffix += 1;
    }
}

fn authored_or(source: Option<&str>, generated: impl FnOnce() -> String) -> String {
    match source {
        Some(name) if !name.is_empty() => name.to_owned(),
        _ => generated(),
    }
}
