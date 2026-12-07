use gltf::{Node, Scene};

use crate::{ImportError, content::Node as ContentNode};

use super::{content_index, transform::local_transform};

pub(super) fn read_scene(
    scene: &Scene<'_>,
    stem: &str,
) -> Result<(Vec<u32>, Vec<ContentNode>), ImportError> {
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
        let index = content_index(nodes.len())?;
        let (translate, rotate, scale) = local_transform(&node);
        let geometry = node
            .mesh()
            .map(|mesh| content_index(mesh.index()))
            .transpose()?;
        nodes.push(ContentNode {
            name: node_name(&node, stem),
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
            stack.push((child, Some(index as usize)));
        }
    }
    Ok((roots, nodes))
}

fn node_name(node: &Node<'_>, stem: &str) -> String {
    match node.name() {
        Some(name) if !name.is_empty() => name.to_owned(),
        _ => format!("{stem}_{}", node.index()),
    }
}
