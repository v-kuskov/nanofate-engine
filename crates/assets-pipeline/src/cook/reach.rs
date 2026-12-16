// SPDX-License-Identifier: GPL-3.0-or-later

//! The reachability walk that the Bundle Record and the validation share: the
//! Members that a set of roots reaches through the Dependency Edges.

use std::collections::{BTreeMap, BTreeSet};

use assets::AssetId;

/// Returns every Member that `roots` reach through `edges`.
///
/// The walk starts at `roots` and follows the Dependency Edges of `edges`, so
/// a Member stays reached however deep the edge that reaches it lies.
pub(crate) fn closure(
    roots: &BTreeSet<AssetId>,
    edges: &BTreeMap<AssetId, BTreeSet<AssetId>>,
) -> BTreeSet<AssetId> {
    let mut reached = BTreeSet::new();
    let mut pending: Vec<AssetId> = roots.iter().copied().collect();
    while let Some(member) = pending.pop() {
        if !reached.insert(member) {
            continue;
        }
        if let Some(dependencies) = edges.get(&member) {
            pending.extend(dependencies);
        }
    }
    reached
}
