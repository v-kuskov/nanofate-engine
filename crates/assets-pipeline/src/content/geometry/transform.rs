use assets::NodeAssetTransform;
use gltf::{Node, scene::Transform};

use crate::{AssetImportError, UnsupportedFeature};

const MATRIX_TOLERANCE: f32 = 1e-4;

pub(super) type Matrix = [[f32; 4]; 4];

pub(super) fn into_z_up(vector: [f32; 3]) -> [f32; 3] {
    [vector[0], -vector[2], vector[1]]
}

pub(super) fn scale_into_z_up(scale: [f32; 3]) -> [f32; 3] {
    [scale[0], scale[2], scale[1]]
}

pub(super) fn axis_into_z_up(value: [f32; 4]) -> [f32; 4] {
    let [x, y, z, w] = value;
    let [x, y, z] = into_z_up([x, y, z]);
    [x, y, z, w]
}

pub(super) fn matrix_into_z_up(matrix: [[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let rotated = matrix.map(axis_into_z_up);
    let negated = rotated[2].map(|value| -value);
    [rotated[0], negated, rotated[1], rotated[3]]
}

pub(super) fn node_transform(node: &Node<'_>) -> Result<NodeAssetTransform, AssetImportError> {
    match node.transform() {
        Transform::Decomposed {
            translation,
            rotation,
            scale,
        } => {
            if scale.contains(&0.0) {
                return Err(UnsupportedFeature::ZeroScale.into());
            }
            Ok(NodeAssetTransform {
                translate: into_z_up(translation),
                rotate: axis_into_z_up(rotation),
                scale: scale_into_z_up(scale),
            })
        }
        Transform::Matrix { matrix } => {
            if column_scale(&matrix).contains(&0.0) {
                return Err(UnsupportedFeature::ZeroScale.into());
            }

            let (translate, rotate, scale) = Transform::Matrix { matrix }.decomposed();
            if !same_matrix(&matrix, &composition(translate, rotate, scale)) {
                return Err(UnsupportedFeature::MatrixShear.into());
            }

            let (translate, rotate, scale) = Transform::Matrix {
                matrix: matrix_into_z_up(matrix),
            }
            .decomposed();
            Ok(NodeAssetTransform {
                translate,
                rotate,
                scale,
            })
        }
    }
}

pub(super) fn column_scale(matrix: &[[f32; 4]; 4]) -> [f32; 3] {
    [0, 1, 2].map(|column| {
        let [x, y, z, _] = matrix[column];
        x.mul_add(x, y.mul_add(y, z * z)).sqrt()
    })
}

pub(super) fn composition(translate: [f32; 3], rotate: [f32; 4], scale: [f32; 3]) -> [[f32; 4]; 4] {
    let [x, y, z, w] = rotate;
    let rotation = [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y - z * w),
            2.0 * (x * z + y * w),
        ],
        [
            2.0 * (x * y + z * w),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z - x * w),
        ],
        [
            2.0 * (x * z - y * w),
            2.0 * (y * z + x * w),
            1.0 - 2.0 * (x * x + y * y),
        ],
    ];

    let mut matrix = [[0.0; 4]; 4];
    for column in 0..3 {
        for row in 0..3 {
            matrix[column][row] = rotation[row][column] * scale[column];
        }
    }
    matrix[3] = [translate[0], translate[1], translate[2], 1.0];
    matrix
}

pub(super) fn multiply(left: &Matrix, right: &Matrix) -> Matrix {
    let mut product = [[0.0; 4]; 4];
    for (column, values) in product.iter_mut().enumerate() {
        for (row, value) in values.iter_mut().enumerate() {
            *value = (0..4)
                .map(|axis| left[axis][row] * right[column][axis])
                .sum();
        }
    }
    product
}

pub(super) fn same_matrix(left: &[[f32; 4]; 4], right: &[[f32; 4]; 4]) -> bool {
    left.iter()
        .flatten()
        .zip(right.iter().flatten())
        .all(|(left, right)| {
            (left - right).abs() <= MATRIX_TOLERANCE * (1.0 + left.abs().max(right.abs()))
        })
}

pub(super) fn same_transform(left: NodeAssetTransform, right: NodeAssetTransform) -> bool {
    left.translate == right.translate && left.rotate == right.rotate && left.scale == right.scale
}
