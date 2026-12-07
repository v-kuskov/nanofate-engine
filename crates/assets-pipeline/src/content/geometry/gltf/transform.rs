use gltf::{Node, scene::Transform};

pub(super) fn local_transform(node: &Node<'_>) -> ([f32; 3], [f32; 4], [f32; 3]) {
    match node.transform() {
        Transform::Decomposed {
            translation,
            rotation,
            scale,
        } => (
            into_z_up(translation),
            axis_into_z_up(rotation),
            scale_into_z_up(scale),
        ),
        Transform::Matrix { matrix } => Transform::Matrix {
            matrix: matrix_into_z_up(matrix),
        }
        .decomposed(),
    }
}

pub(super) fn into_z_up(vector: [f32; 3]) -> [f32; 3] {
    [vector[0], -vector[2], vector[1]]
}

fn scale_into_z_up(scale: [f32; 3]) -> [f32; 3] {
    [scale[0], scale[2], scale[1]]
}

fn axis_into_z_up(value: [f32; 4]) -> [f32; 4] {
    let [x, y, z, w] = value;
    let [x, y, z] = into_z_up([x, y, z]);
    [x, y, z, w]
}

fn matrix_into_z_up(matrix: [[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let rotated = matrix.map(axis_into_z_up);
    let negated = rotated[2].map(|value| -value);
    [rotated[0], negated, rotated[1], rotated[3]]
}
