use assets::NodeAssetTransform;
use glam::Vec3;
use gltf::{Node, scene::Transform};

use crate::{AssetImportError, UnsupportedFeature};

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

fn column_scale(matrix: &[[f32; 4]; 4]) -> [f32; 3] {
    [0, 1, 2].map(|column| {
        let [x, y, z, _] = matrix[column];
        Vec3::new(x, y, z).length()
    })
}

pub(super) fn same_transform(left: NodeAssetTransform, right: NodeAssetTransform) -> bool {
    left.translate == right.translate && left.rotate == right.rotate && left.scale == right.scale
}
