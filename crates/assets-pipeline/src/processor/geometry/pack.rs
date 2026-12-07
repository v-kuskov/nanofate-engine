use assets::{MeshBoundsAsset, MeshletAssetBounds};
use glam::Vec3;

pub(super) fn unit(mesh: &MeshBoundsAsset) -> f32 {
    mesh.radius.max(1.0) / 32767.0
}

pub(super) fn unit_scale(max_abs: f32) -> f32 {
    let exponent = max_abs.to_bits() & 0x7f80_0000;
    let mantissa = max_abs.to_bits() & 0x007f_ffff;
    let scale = match mantissa {
        0 => exponent,
        _ => exponent + 0x0080_0000,
    };
    f32::from_bits(scale).max(1.0)
}

/// The sphere and cull cone of one meshlet, in the space of its mesh.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct MeshletBounds {
    /// Center of the bounds sphere.
    pub(super) center: [f32; 3],
    /// Radius of the bounds sphere.
    pub(super) radius: f32,
    /// Apex of the cull cone.
    pub(super) cone_apex: [f32; 3],
    /// Unit axis of the cull cone.
    pub(super) cone_axis: [f32; 3],
    /// Cosine of the cull cone's half-angle; `1.0` marks a cone that culls nothing.
    pub(super) cone_cutoff: f32,
}

pub(super) fn pack(bounds: MeshletBounds, mesh: MeshBoundsAsset) -> MeshletAssetBounds {
    let unit = unit(&mesh);
    if bounds.radius == 0.0 {
        return MeshletAssetBounds {
            center: [0; 3],
            radius: packed_radius(mesh.radius, unit),
            cone_apex: [0; 3],
            cone_axis: oct_encode([0.0, 0.0, 1.0]),
            cone_cutoff: 32767,
        };
    }
    MeshletAssetBounds {
        center: pack_offset(bounds.center, mesh.center, unit),
        radius: packed_radius(bounds.radius, unit),
        cone_apex: pack_offset(bounds.cone_apex, mesh.center, unit),
        cone_axis: oct_encode(bounds.cone_axis),
        cone_cutoff: pack_cutoff(bounds.cone_cutoff),
    }
}

pub(super) fn sphere(bounds: MeshletAssetBounds, mesh: MeshBoundsAsset) -> ([f32; 3], f32) {
    let unit = unit(&mesh);
    (
        [0, 1, 2].map(|axis| mesh.center[axis] + f32::from(bounds.center[axis]) * unit),
        f32::from(bounds.radius) * unit,
    )
}

pub(super) fn oct_encode(vector: [f32; 3]) -> [i16; 2] {
    let vector = Vec3::from_array(vector).normalize();
    let projected = vector / vector.abs().element_sum();
    let folded = match projected.z < 0.0 {
        true => Vec3::new(
            (1.0 - projected.y.abs()) * projected.x.signum(),
            (1.0 - projected.x.abs()) * projected.y.signum(),
            projected.z,
        ),
        false => projected,
    };
    [snorm(folded.x), snorm(folded.y)]
}

fn pack_offset(point: [f32; 3], center: [f32; 3], unit: f32) -> [i16; 3] {
    [0, 1, 2].map(|axis| {
        let offset = (point[axis] - center[axis]) / unit;
        offset.clamp(-32767.0, 32767.0).round() as i16
    })
}

fn packed_radius(radius: f32, unit: f32) -> u16 {
    let radius = (radius / unit).ceil() + 2.0;
    assert!(
        radius <= 2.0 * 32767.0,
        "a meshlet sphere is larger than twice the radius of its mesh"
    );
    radius as u16
}

fn pack_cutoff(cutoff: f32) -> i16 {
    if cutoff >= 1.0 {
        return 32767;
    }
    ((cutoff * 32767.0).floor().max(-32767.0)) as i16
}

fn snorm(value: f32) -> i16 {
    (value.clamp(-1.0, 1.0) * 32767.0).round() as i16
}

#[cfg(test)]
mod tests {
    use super::*;

    const MESH: MeshBoundsAsset = MeshBoundsAsset {
        center: [2.0, 0.0, 0.0],
        radius: 4.0,
    };

    fn decode_oct(encoded: [i16; 2]) -> [f32; 3] {
        let x = f32::from(encoded[0]) / 32767.0;
        let y = f32::from(encoded[1]) / 32767.0;
        let z = 1.0 - x.abs() - y.abs();
        let folded = match z < 0.0 {
            true => Vec3::new(
                (1.0 - y.abs()) * x.signum(),
                (1.0 - x.abs()) * y.signum(),
                z,
            ),
            false => Vec3::new(x, y, z),
        };
        folded.normalize().to_array()
    }

    #[test]
    fn the_scale_is_the_next_power_of_two_at_or_above_the_largest_component() {
        assert_eq!(unit_scale(0.0), 1.0);
        assert_eq!(unit_scale(0.5), 1.0);
        assert_eq!(unit_scale(1.0), 1.0);
        assert_eq!(unit_scale(3.0), 4.0);
        assert_eq!(unit_scale(4.0), 4.0, "a power of two keeps its own scale");
        assert_eq!(unit_scale(5.0), 8.0);
        assert_eq!(unit_scale(32767.0), 32768.0);
        for component in [0.0, 0.25, 1.0, 2.0, 3.0, 7.0, 40.0, 1024.0] {
            let scale = unit_scale(component);
            assert!(scale >= 1.0, "the scale {scale} is below 1.0");
            assert!(scale >= component, "the scale {scale} is below {component}");
            assert!(
                scale < 2.0 * component.max(1.0),
                "the scale {scale} of {component} is not the smallest power of two"
            );
        }
    }

    #[test]
    fn a_known_meshlet_pins_the_packed_values() {
        let packed = pack(
            MeshletBounds {
                center: [5.0, 0.0, 0.0],
                radius: 1.0,
                cone_apex: [2.0, 0.0, 0.0],
                cone_axis: [0.0, 1.0, 0.0],
                cone_cutoff: 0.5,
            },
            MESH,
        );

        assert_eq!(packed.center, [24575, 0, 0]);
        assert_eq!(packed.radius, 8194);
        assert_eq!(packed.cone_apex, [0, 0, 0]);
        assert_eq!(packed.cone_axis, [0, 32767]);
        assert_eq!(packed.cone_cutoff, 16383);
    }

    #[test]
    fn a_meshlet_without_a_surface_takes_the_mesh_sphere() {
        let packed = pack(
            MeshletBounds {
                center: [9.0, 9.0, 9.0],
                radius: 0.0,
                cone_apex: [9.0, 9.0, 9.0],
                cone_axis: [0.0, 0.0, 1.0],
                cone_cutoff: 0.25,
            },
            MESH,
        );

        assert_eq!(packed.center, [0; 3]);
        assert_eq!(packed.cone_apex, [0; 3]);
        assert_eq!(packed.cone_cutoff, 32767);
        assert!(f32::from(packed.radius) * unit(&MESH) >= MESH.radius);
    }

    #[test]
    fn a_packed_radius_never_falls_below_its_source() {
        for radius in [0.0, 0.5, 1.0, 1.5, 2.0, 7.0] {
            let packed = pack(
                MeshletBounds {
                    center: [2.0, 0.0, 0.0],
                    radius,
                    cone_apex: [2.0, 0.0, 0.0],
                    cone_axis: [0.0, 0.0, 1.0],
                    cone_cutoff: 1.0,
                },
                MESH,
            );
            assert!(
                f32::from(packed.radius) * unit(&MESH) >= radius,
                "the restored radius of {radius} is below its source"
            );
        }
    }

    #[test]
    #[should_panic(expected = "a meshlet sphere is larger than twice the radius of its mesh")]
    fn a_sphere_above_twice_the_mesh_radius_is_rejected() {
        pack(
            MeshletBounds {
                center: [2.0, 0.0, 0.0],
                radius: 2.0 * MESH.radius + 1.0,
                cone_apex: [2.0, 0.0, 0.0],
                cone_axis: [0.0, 0.0, 1.0],
                cone_cutoff: 1.0,
            },
            MESH,
        );
    }

    #[test]
    fn oct_encode_restores_an_axis_a_pole_and_a_negative_z_vector() {
        for source in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]] {
            let restored = decode_oct(oct_encode(source));
            for (axis, component) in restored.iter().enumerate() {
                assert!(
                    (component - source[axis]).abs() <= 2.0 / 32767.0,
                    "the restored vector {restored:?} is not within 2/32767 of {source:?}"
                );
            }
        }
        assert_eq!(oct_encode([1.0, 0.0, 0.0]), [32767, 0]);
        assert_eq!(oct_encode([0.0, 1.0, 0.0]), [0, 32767]);
        assert_eq!(oct_encode([0.0, 0.0, -1.0]), [32767, 32767]);
    }

    #[test]
    fn snorm_rounds_to_the_nearest_unit() {
        assert_eq!(snorm(0.5), 16384);
        assert_eq!(snorm(-0.5), -16384);
        assert_eq!(snorm(1.0), 32767);
        assert_eq!(snorm(-1.0), -32767);
        assert_eq!(snorm(4.0), 32767, "a value above one is clamped");
    }

    #[test]
    fn pack_offset_clamps_a_point_outside_the_mesh_sphere() {
        assert_eq!(
            pack_offset([40000.0, -40000.0, 1.0], [0.0; 3], 1.0),
            [32767, -32767, 1]
        );
    }
}
