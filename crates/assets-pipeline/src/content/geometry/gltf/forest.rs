use gltf::{Node, Scene};

use crate::{ImportError, content::Node as ContentNode};

use super::content_index;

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
        nodes.push(ContentNode {
            name: node_name(&node, stem),
            translate: [0.0; 3],
            rotate: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            children: Vec::new(),
            geometry: None,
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
