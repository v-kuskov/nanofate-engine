use gltf::{Node, Scene};

use crate::{
    AssetImportError,
    content::{
        Node as ContentNode, NodeIndex,
        names::{self, node_name, unique},
    },
};

use super::{content_index, transform::local_transform};

pub(super) fn read_scene(
    scene: &Scene<'_>,
    stem: &str,
) -> Result<(Vec<NodeIndex>, Vec<ContentNode>), AssetImportError> {
    let mut taken = names::taken(scene_nodes(scene).into_iter().map(|node| node.name()));
    let mut nodes: Vec<ContentNode> = Vec::new();
    let mut roots = Vec::new();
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
            None => roots.push(index),
        }
        for child in node.children().collect::<Vec<_>>().into_iter().rev() {
            stack.push((child, Some(index.position() as usize)));
        }
    }
    Ok((roots, nodes))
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
