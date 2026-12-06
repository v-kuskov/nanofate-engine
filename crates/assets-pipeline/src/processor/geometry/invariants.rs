//! Checks the invariants of a packed payload in debug builds.

use assets::{GeometryAsset, NodeAsset};

#[cfg(debug_assertions)]
pub(super) fn check_invariants(asset: &GeometryAsset) {
    assert_eq!(
        asset.positions.len(),
        asset.attributes.len(),
        "the position and attribute arrays are not parallel"
    );
    assert_eq!(
        asset.bounds.len(),
        asset.meshes.len(),
        "the bounds array is not parallel to the meshes"
    );
    assert_eq!(
        asset.meshlet_bounds.len(),
        asset.meshlets.len(),
        "the meshlet bounds array is not parallel to the meshlets"
    );
    assert_eq!(
        asset.model_names.len(),
        asset.models.len(),
        "the model name table is not parallel to the models"
    );

    cover(
        "detail",
        asset.details.len(),
        asset
            .meshes
            .iter()
            .map(|mesh| (mesh.first_detail, mesh.detail_count)),
    );
    cover(
        "mesh",
        asset.meshes.len(),
        asset
            .models
            .iter()
            .map(|model| (model.first_mesh, model.mesh_count)),
    );
    cover(
        "meshlet",
        asset.meshlets.len(),
        asset
            .details
            .iter()
            .filter_map(|detail| detail.lod)
            .map(|lod| (lod.first_meshlet, lod.meshlet_count)),
    );
    cover(
        "collision mesh",
        asset.collision_meshes.len(),
        asset.meshes.iter().filter_map(|mesh| {
            mesh.collision_index
                .map(|first| (first, mesh.collision_count))
        }),
    );

    for (position, mesh) in asset.meshes.iter().enumerate() {
        let first = mesh.first_detail as usize;
        let details = &asset.details[first..first + mesh.detail_count as usize];
        for pair in details.windows(2) {
            assert!(
                pair[0].threshold > pair[1].threshold,
                "the detail thresholds of mesh {position} are not strictly descending"
            );
        }
        if let Some((_, before)) = details.split_last() {
            for detail in before {
                assert!(
                    detail.lod.is_some(),
                    "a detail level of mesh {position} has no geometry and is not the last level"
                );
            }
        }
        match mesh.collision_index {
            Some(_) => assert!(
                mesh.collision_count >= 1,
                "the collider range of mesh {position} is empty"
            ),
            None => assert_eq!(
                mesh.collision_count, 0,
                "mesh {position} has hulls and no collider index"
            ),
        }
        assert!(
            (mesh.name_index as usize) < asset.mesh_names.len(),
            "the name index of mesh {position} is outside the mesh name table"
        );
    }

    for (position, material) in asset.materials.iter().enumerate() {
        assert!(
            (material.name_index as usize) < asset.material_names.len(),
            "the name index of material {position} is outside the material name table"
        );
    }
    for (position, meshlet) in asset.meshlets.iter().enumerate() {
        assert!(
            (meshlet.material_index as usize) < asset.materials.len(),
            "the material index of meshlet {position} is outside the material array"
        );
    }

    for (position, model) in asset.models.iter().enumerate() {
        let node_count = model.nodes.len();
        assert_eq!(
            model.transformations.len(),
            node_count,
            "the transformations of model {position} are not parallel to its nodes"
        );
        assert_eq!(
            model.node_names.len(),
            node_count,
            "the node names of model {position} are not parallel to its nodes"
        );
        let mut visits = vec![0u32; node_count];
        let mut linked = vec![false; node_count];
        let mut pending = model.roots.clone();
        while let Some(node) = pending.pop() {
            let index = node as usize;
            assert!(
                index < node_count,
                "a root or node link of model {position} is outside its node array"
            );
            visits[index] += 1;
            assert_eq!(
                visits[index], 1,
                "a node of model {position} is reached more than once from the roots"
            );
            let mut sibling = model.nodes[index].first_child;
            while sibling != NodeAsset::NONE {
                let link = sibling as usize;
                assert!(
                    link < node_count,
                    "a child link of model {position} is outside its node array"
                );
                assert!(
                    !linked[link],
                    "a node of model {position} has two parents or a link cycle"
                );
                linked[link] = true;
                pending.push(sibling);
                sibling = model.nodes[link].next_sibling;
            }
        }
        assert!(
            visits.iter().all(|count| *count == 1),
            "a node of model {position} is not reached from the roots"
        );
        for &(node, mesh) in &model.node_meshes {
            assert!(
                (node as usize) < node_count,
                "a node-mesh pair of model {position} names a node outside its node array"
            );
            assert!(
                mesh >= model.first_mesh && mesh < model.first_mesh + model.mesh_count,
                "a node-mesh pair of model {position} names a mesh outside its mesh range"
            );
        }
    }

    let mut next_vertex = 0usize;
    let mut next_index = 0usize;
    for (position, meshlet) in asset.meshlets.iter().enumerate() {
        assert_eq!(
            meshlet.first_vertex as usize, next_vertex,
            "the vertex windows of the meshlets do not cover the position array once"
        );
        assert_eq!(
            meshlet.first_index as usize, next_index,
            "the strips of the meshlets do not cover the index array once"
        );
        let first_index = meshlet.first_index as usize;
        let end_index = first_index + meshlet.triangle_count as usize + 2;
        assert!(
            end_index <= asset.indices.len(),
            "the strip of meshlet {position} is outside the index array"
        );
        let strip = &asset.indices[first_index..end_index];
        let window = strip
            .iter()
            .copied()
            .max()
            .map_or(0, |largest| usize::from(largest) + 1);
        for &index in strip {
            assert!(
                usize::from(index) < window,
                "a strip index of meshlet {position} is outside its vertex window"
            );
        }
        next_vertex += window;
        next_index = end_index;
    }
    assert_eq!(
        next_vertex,
        asset.positions.len(),
        "the meshlet windows do not cover the position array once"
    );
    assert_eq!(
        next_index,
        asset.indices.len(),
        "the meshlets do not cover the index array once"
    );
}

#[cfg(debug_assertions)]
fn cover(what: &str, length: usize, ranges: impl Iterator<Item = (u32, u32)>) {
    let mut covered = vec![0u8; length];
    for (first, count) in ranges {
        let first = first as usize;
        let end = first + count as usize;
        assert!(
            end <= length,
            "a {what} range ends at {end} and the array has {length}"
        );
        for slot in &mut covered[first..end] {
            *slot += 1;
        }
    }
    assert!(
        covered.iter().all(|count| *count == 1),
        "the {what} ranges do not cover the array once"
    );
}
