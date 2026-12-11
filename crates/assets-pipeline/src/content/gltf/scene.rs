// SPDX-License-Identifier: GPL-3.0-or-later

use gltf::{Node, Scene};

use crate::{
    AssetImportError,
    content::{
        Node as ContentNode, NodeIndex, ROOT_NAME,
        names::{self, node_name, unique},
    },
};

use super::{content_index, transform::local_transform};

pub(super) fn read_scene(
    scene: &Scene<'_>,
    stem: &str,
) -> Result<Vec<ContentNode>, AssetImportError> {
    let source_nodes = scene_nodes(scene);
    for node in &source_nodes {
        if node.name() == Some(ROOT_NAME) {
            log::error!(
                "node {} carries the name {ROOT_NAME}, which the root reserves",
                node.index()
            );
            return Err(AssetImportError::InvalidContent);
        }
    }
    let mut taken = names::taken(source_nodes.iter().map(|node| node.name()));
    let mut nodes = vec![root_node()];
    let mut stack: Vec<(Node<'_>, Option<usize>)> = scene
        .nodes()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(|node| (node, None))
        .collect();
    while let Some((node, parent)) = stack.pop() {
        let index: NodeIndex = content_index(nodes.len())?;
        let (translate, rotate, scale) = local_transform(&node);
        let geometry = node
            .mesh()
            .map(|mesh| content_index(mesh.index()))
            .transpose()?;
        let mut name = node_name(stem, node.index(), node.name());
        if node.name().is_none_or(str::is_empty) {
            name = unique(name, &mut taken);
        }
        nodes.push(ContentNode {
            name,
            translate,
            rotate,
            scale,
            children: Vec::new(),
            geometry,
        });
        match parent {
            Some(parent) => nodes[parent].children.push(index),
            None => nodes[0].children.push(index),
        }
        for child in node.children().collect::<Vec<_>>().into_iter().rev() {
            stack.push((child, Some(index.position() as usize)));
        }
    }
    Ok(nodes)
}

/// Returns the one root node of the content.
fn root_node() -> ContentNode {
    ContentNode {
        name: ROOT_NAME.to_owned(),
        translate: [0.0; 3],
        rotate: [0.0, 0.0, 0.0, 1.0],
        scale: [1.0; 3],
        children: Vec::new(),
        geometry: None,
    }
}

fn scene_nodes<'a>(scene: &Scene<'a>) -> Vec<Node<'a>> {
    let mut stack: Vec<Node<'a>> = scene.nodes().collect();
    let mut nodes = Vec::new();
    while let Some(node) = stack.pop() {
        stack.extend(node.children());
        nodes.push(node);
    }
    nodes
}
