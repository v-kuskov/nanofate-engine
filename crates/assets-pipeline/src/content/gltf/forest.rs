use gltf::{Node, Scene};

use crate::{
    ImportError,
    content::{Node as ContentNode, NodeIndex},
};

use super::{content_index, name_or, transform::local_transform};

pub(super) fn read_scene(
    scene: &Scene<'_>,
    stem: &str,
) -> Result<(Vec<NodeIndex>, Vec<ContentNode>), ImportError> {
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
        nodes.push(ContentNode {
            name: name_or(node.name(), || format!("{stem}_{}", node.index())),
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
