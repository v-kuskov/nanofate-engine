use gltf::{Node, scene::Transform};

use crate::content::frame;

pub(super) fn local_transform(node: &Node<'_>) -> ([f32; 3], [f32; 4], [f32; 3]) {
    match node.transform() {
        Transform::Decomposed {
            translation,
            rotation,
            scale,
        } => (
            frame::point(translation),
            frame::quaternion(rotation),
            frame::scale(scale),
        ),
        Transform::Matrix { matrix } => Transform::Matrix {
            matrix: frame::matrix(matrix),
        }
        .decomposed(),
    }
}
