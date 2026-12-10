use std::sync::{Arc, Mutex, Once};

use assets::{
    Asset, AssetRef, CollisionMeshAsset, MeshBoundsAsset, MeshLodAsset, MeshletAsset,
    MeshletAssetBounds, ModelAsset, NodeAsset, NodeAssetTransform,
};
use assets_pipeline::{
    AssetProcessingError,
    config::{ConfigChain, ConfigChains, ContentConfig},
    content::{
        Geometry, GeometryContent, GeometryContentParts, GeometryIndex, Image, ImageData,
        ImageIndex, Index, Material, MaterialIndex, Node, NodeIndex, Primitive, ROOT_NAME, UvSet,
    },
    dependency::DependencyContext,
    processor::{ContentProcessor, ModelProcessor, ModelSettings, ProcessorRegistry},
};
use glam::Vec3;
use speedy::{Readable, Writable};
use vfs::{MemorySource, Mount, MountPoint, Vfs, VfsPath};

static RECORDS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static CAPTURE: Once = Once::new();

struct Recorder;

impl log::Log for Recorder {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &log::Record<'_>) {
        RECORDS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(record.args().to_string());
    }

    fn flush(&self) {}
}

fn capture_records() {
    CAPTURE.call_once(|| {
        log::set_logger(&Recorder).expect("the logger is installed once per test binary");
        log::set_max_level(log::LevelFilter::Warn);
    });
}

fn clear_records() {
    RECORDS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clear();
}

fn records() -> Vec<String> {
    RECORDS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

const TRIANGLE: [[f32; 3]; 3] = [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
const UVS: [[f32; 2]; 3] = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];
const QUARTER_TURN_Y: [f32; 4] = [0.0, 0.707_106_77, 0.0, 0.707_106_77];
const QUARTER_TURN_Z: [f32; 4] = [0.0, 0.0, 0.707_106_77, 0.707_106_77];

fn difference(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {
    (Vec3::from_array(left) - Vec3::from_array(right)).to_array()
}

fn normalized(vector: [f32; 3]) -> [f32; 3] {
    let vector = Vec3::from_array(vector);
    (vector / Vec3::splat(vector.length())).to_array()
}

fn length(vector: [f32; 3]) -> f32 {
    Vec3::from_array(vector).length()
}

fn oct_decode(encoded: [i16; 2]) -> [f32; 3] {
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

fn png() -> Vec<u8> {
    let image = image::RgbaImage::from_fn(2, 2, |x, y| image::Rgba([x as u8, y as u8, 7, 255]));
    let mut data = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(image)
        .write_to(&mut data, image::ImageFormat::Png)
        .unwrap();
    data.into_inner()
}

fn stored_vertices(asset: &ModelAsset, detail: usize) -> Vec<([f32; 3], [f32; 2])> {
    let lod = detail_lod(asset, detail);
    let mut vertices = Vec::new();
    for meshlet in meshlets_of(asset, detail) {
        for offset in 0..window_of(asset, *meshlet) {
            let index = meshlet.first_vertex as usize + offset;
            vertices.push((
                stored_position(asset, lod, index),
                asset.attributes[index]
                    .uv
                    .map(|component| f32::from(component) * lod.uv_scale / 32767.0),
            ));
        }
    }
    vertices
}

const PLANE_QUAD: [[f32; 3]; 6] = [
    [0.0, 0.0, 0.0],
    [1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0],
    [1.0, 0.0, 0.0],
    [1.0, 0.0, 1.0],
    [0.0, 0.0, 1.0],
];

const PLANE_QUAD_INDICES: [u32; 6] = [0, 1, 2, 3, 4, 5];

const MAX_MESHLET_VERTICES: usize = 256;
const MAX_MESHLET_PRIMITIVES: u32 = 256;
const TARGET_MESHLET_VERTICES: usize = 64;
const TARGET_MESHLET_TRIANGLES: usize = 126;

#[test]
fn detail_thresholds_are_descending() {
    let mut fixture = ContentFixture::new();
    let geometry = triangle_geometry(&mut fixture);
    let group = fixture.node("group");
    let low = fixture.mesh_node("a", geometry);
    let high = fixture.mesh_node("a-50", geometry);
    fixture.children(group, &[low, high]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    assert_eq!(
        asset
            .details
            .iter()
            .map(|detail| detail.threshold.get())
            .collect::<Vec<_>>(),
        vec![50, 0]
    );
    assert!(asset.details.iter().all(|detail| detail.lod.is_some()));
    assert_eq!(asset.meshes.len(), 1);
    assert_eq!(asset.meshes[0].first_detail, 0);
    assert_eq!(asset.meshes[0].detail_count, 2);
    assert_eq!(asset.node_names, vec!["__ROOT__", "group", "a"]);
    assert_eq!(asset.node_meshes, vec![(2, 0)]);
}

#[test]
fn a_name_without_a_detail_suffix_has_threshold_zero() {
    let mut fixture = ContentFixture::new();
    let geometry = triangle_geometry(&mut fixture);
    let node = fixture.mesh_node("wall", geometry);
    fixture.roots(&[node]);

    let asset = packed(fixture.build());

    assert_eq!(asset.node_names, vec!["__ROOT__", "wall"]);
    assert_eq!(asset.details.len(), 1);
    assert_eq!(asset.details[0].threshold.get(), 0);
    assert!(asset.details[0].lod.is_some());
}

#[test]
fn a_suffix_outside_the_threshold_range_is_a_normal_name() {
    let mut fixture = ContentFixture::new();
    let geometry = triangle_geometry(&mut fixture);
    let node = fixture.mesh_node("wall-101", geometry);
    fixture.roots(&[node]);

    let asset = packed(fixture.build());

    assert_eq!(asset.node_names, vec!["__ROOT__", "wall-101"]);
    assert_eq!(asset.details.len(), 1);
    assert_eq!(asset.details[0].threshold.get(), 0);
    assert!(asset.details[0].lod.is_some());
}

#[test]
fn two_equal_chains_share_one_mesh() {
    let mut fixture = ContentFixture::new();
    let geometry = triangle_geometry(&mut fixture);
    let group = fixture.node("group");
    let first = fixture.mesh_node("wall", geometry);
    let copy = fixture.mesh_node("wall_copy", geometry);
    fixture.children(group, &[first, copy]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    assert_eq!(asset.meshes.len(), 1);
    assert_eq!(
        asset.node_names,
        vec!["__ROOT__", "group", "wall", "wall_copy"]
    );
    assert_eq!(asset.node_meshes, vec![(2, 0), (3, 0)]);
}

#[test]
fn material_fields_round_trip() {
    let mut fixture = ContentFixture::new();
    let image = fixture.image("albedo", ImageData::Embedded(png()));
    let painted = fixture.material(Material {
        base_color: [0.25, 0.5, 0.75, 1.0],
        metallic: 0.25,
        roughness: 0.5,
        emissive_color: [0.1, 0.2, 0.3],
        emissive_power: 2.5,
        base_color_map: Some(image),
        ..content_material("painted")
    });
    let painted_geometry = fixture.geometry(vec![content_primitive(
        &TRIANGLE,
        Some(&[0, 1, 2]),
        Some(painted),
    )]);
    let plain_geometry = triangle_geometry(&mut fixture);
    let painted_node = fixture.mesh_node("painted", painted_geometry);
    let plain_node = fixture.mesh_node("plain", plain_geometry);
    fixture.roots(&[painted_node, plain_node]);

    let asset = packed(fixture.build());

    assert_eq!(asset.materials.len(), 2);
    assert_eq!(
        asset.material_names,
        vec![
            String::from("painted"),
            String::from("thing_material_default")
        ]
    );
    let painted = &asset.materials[0];
    assert_eq!(painted.base_color, [0.25, 0.5, 0.75, 1.0]);
    assert_eq!(painted.metallic, 0.25);
    assert_eq!(painted.roughness, 0.5);
    assert_eq!(painted.emissive_color, [0.1, 0.2, 0.3]);
    assert_eq!(painted.emissive_power, 2.5);
    assert!(
        is_subasset(&painted.base_color_map),
        "the base color map is the Subasset of the embedded image"
    );
    assert!(painted.metallic_roughness_map.is_none());
    assert!(painted.normal_map.is_none());
    assert!(painted.occlusion_map.is_none());
    assert!(painted.emissive_map.is_none());
    let plain = &asset.materials[1];
    assert_eq!(plain.base_color, [1.0; 4]);
    assert_eq!(plain.metallic, 1.0);
    assert_eq!(plain.roughness, 1.0);
    assert_eq!(plain.emissive_color, [0.0; 3]);
    assert_eq!(plain.emissive_power, 1.0);
    assert!(plain.base_color_map.is_none());
    assert!(plain.metallic_roughness_map.is_none());
    assert!(plain.normal_map.is_none());
    assert!(plain.occlusion_map.is_none());
    assert!(plain.emissive_map.is_none());
    assert!(
        asset
            .meshlets
            .iter()
            .all(|meshlet| (meshlet.material_index as usize) < asset.materials.len())
    );
}

#[test]
fn image_refs_survive_the_payload() {
    let mut fixture = ContentFixture::new();
    let embedded = fixture.image("albedo", ImageData::Embedded(png()));
    let path = VfsPath::new("/content/textures/albedo.png").unwrap();
    let file = fixture.image("albedo_file", ImageData::File(path.clone()));
    let painted = fixture.material(Material {
        base_color_map: Some(file),
        normal_map: Some(embedded),
        ..content_material("painted")
    });
    let geometry = fixture.geometry(vec![content_primitive(
        &TRIANGLE,
        Some(&[0, 1, 2]),
        Some(painted),
    )]);
    let node = fixture.mesh_node("wall", geometry);
    fixture.roots(&[node]);

    let payload = packed(fixture.build()).write_to_vec().unwrap();
    let loaded = ModelAsset::read_from_buffer_copying_data(&payload).unwrap();

    assert!(
        is_subasset(&loaded.materials[0].base_color_map),
        "the image file that the material names survives the payload"
    );
    assert!(
        is_subasset(&loaded.materials[0].normal_map),
        "the Subasset that the material names survives the payload"
    );
    assert_ne!(
        loaded.materials[0].base_color_map, loaded.materials[0].normal_map,
        "one image file is not one image of the glTF"
    );
}

#[test]
fn materials_are_global() {
    let mut fixture = ContentFixture::new();
    let first = fixture.material(content_material("first"));
    let second = fixture.material(Material {
        base_color: [0.5, 0.5, 0.5, 1.0],
        ..content_material("second")
    });
    let same = fixture.material(content_material("first"));
    let geometry = fixture.geometry(vec![
        content_primitive(&PLANE_QUAD, Some(&PLANE_QUAD_INDICES), Some(first)),
        content_primitive(&TRIANGLE, Some(&[0, 1, 2]), Some(second)),
        content_primitive(&TRIANGLE, Some(&[0, 1, 2]), Some(same)),
    ]);
    let node = fixture.mesh_node("chain", geometry);
    fixture.roots(&[node]);

    let asset = packed(fixture.build());

    assert_eq!(asset.materials.len(), 3);
    assert_eq!(
        asset.material_names,
        vec![
            String::from("first"),
            String::from("second"),
            String::from("first")
        ]
    );
    let mut materials = asset
        .meshlets
        .iter()
        .map(|meshlet| meshlet.material_index)
        .collect::<Vec<_>>();
    materials.sort_unstable();
    materials.dedup();
    assert_eq!(materials, vec![0, 1, 2]);

    let mut ordered = ContentFixture::new();
    let low = ordered.material(content_material("low"));
    let high = ordered.material(content_material("high"));
    let geometry = ordered.geometry(vec![
        content_primitive(&PLANE_QUAD, Some(&PLANE_QUAD_INDICES), Some(high)),
        content_primitive(&TRIANGLE, Some(&[0, 1, 2]), Some(low)),
    ]);
    let node = ordered.mesh_node("ordered", geometry);
    ordered.roots(&[node]);

    let asset = packed(ordered.build());

    assert_eq!(asset.materials.len(), 2);
    let mut materials = asset
        .meshlets
        .iter()
        .map(|meshlet| meshlet.material_index)
        .collect::<Vec<_>>();
    assert_eq!(materials.len(), 2);
    assert!(
        materials.windows(2).all(|pair| pair[0] <= pair[1]),
        "a detail level mixes materials: {materials:?}"
    );
    materials.dedup();
    assert_eq!(materials, vec![0, 1]);

    let mut unused = ContentFixture::new();
    let shared = unused.material(content_material("shared"));
    unused.material(content_material("unused"));
    let geometry = unused.geometry(vec![content_primitive(
        &TRIANGLE,
        Some(&[0, 1, 2]),
        Some(shared),
    )]);
    let node = unused.mesh_node("wall", geometry);
    unused.roots(&[node]);

    let asset = packed(unused.build());

    assert_eq!(asset.materials.len(), 2);
    assert_eq!(
        asset.material_names,
        vec![String::from("shared"), String::from("unused")]
    );
}

#[test]
fn a_missing_image_file_keeps_its_ref() {
    let mut fixture = ContentFixture::new();
    let path = VfsPath::new("/content/models/missing.png").unwrap();
    let image = fixture.image("missing", ImageData::File(path.clone()));
    let textured = fixture.material(Material {
        base_color_map: Some(image),
        ..content_material("textured")
    });
    let geometry = fixture.geometry(vec![
        content_primitive(&TRIANGLE, Some(&[0, 1, 2]), Some(textured)),
        content_primitive(&TRIANGLE, Some(&[0, 1, 2]), None),
    ]);
    let node = fixture.mesh_node("wall", geometry);
    fixture.roots(&[node]);

    let asset = packed(fixture.build());

    assert_eq!(asset.materials.len(), 2);
    assert_eq!(
        asset.material_names,
        vec![
            String::from("textured"),
            String::from("thing_material_default")
        ]
    );
    assert!(
        is_subasset(&asset.materials[0].base_color_map),
        "a missing image file still leaves the ref of its request"
    );
    let mut drawn = asset
        .meshlets
        .iter()
        .map(|meshlet| meshlet.material_index)
        .collect::<Vec<_>>();
    drawn.sort_unstable();
    drawn.dedup();
    assert_eq!(drawn, vec![0, 1]);
}

#[test]
fn an_embedded_image_that_does_not_decode_fails() {
    let mut fixture = ContentFixture::new();
    let image = fixture.image("albedo", ImageData::Embedded(vec![1, 2, 3]));
    let painted = fixture.material(Material {
        base_color_map: Some(image),
        ..content_material("painted")
    });
    let geometry = fixture.geometry(vec![content_primitive(
        &TRIANGLE,
        Some(&[0, 1, 2]),
        Some(painted),
    )]);
    let node = fixture.mesh_node("wall", geometry);
    fixture.roots(&[node]);

    let error = process_content(fixture.build()).expect_err("the image bytes do not decode");

    assert!(
        matches!(error, AssetProcessingError::Unreadable),
        "{error:?}"
    );
}

#[test]
fn one_image_with_two_purposes_is_requested_twice() {
    let mut fixture = ContentFixture::new();
    let image = fixture.image("shared", ImageData::Embedded(png()));
    let color = fixture.material(Material {
        base_color_map: Some(image),
        ..content_material("color")
    });
    let normal = fixture.material(Material {
        normal_map: Some(image),
        ..content_material("normal")
    });
    let geometry = fixture.geometry(vec![
        content_primitive(&TRIANGLE, Some(&[0, 1, 2]), Some(color)),
        content_primitive(&TRIANGLE, Some(&[0, 1, 2]), Some(normal)),
    ]);
    let node = fixture.mesh_node("wall", geometry);
    fixture.roots(&[node]);

    let asset = packed(fixture.build());

    assert!(
        is_subasset(&asset.materials[0].base_color_map),
        "the color slot reads one Subasset"
    );
    assert!(
        is_subasset(&asset.materials[1].normal_map),
        "the normal slot reads another Subasset"
    );
    assert_ne!(
        asset.materials[0].base_color_map, asset.materials[1].normal_map,
        "two purposes give two Subassets"
    );
}

#[test]
fn a_collision_object_keeps_its_own_transform() {
    let mut nested = ContentFixture::new();
    let visual = triangle_geometry(&mut nested);
    let hull = nested.geometry(vec![cube_hull_primitive()]);
    let group = nested.node("group");
    nested.translate(group, [0.0, 0.0, 2.0]);
    let wall = nested.mesh_node("wall", visual);
    let collision = nested.mesh_node("COL-wall", hull);
    nested.children(wall, &[collision]);
    nested.children(group, &[wall]);
    nested.roots(&[group]);

    let asset = packed(nested.build());

    assert_eq!(asset.collision_groups.len(), 1);
    assert_eq!(asset.collision_groups[0].collision_mesh_count, 1);
    assert_eq!(asset.node_colliders, vec![(3, 0)]);
    assert_eq!(asset.nodes[1].first_child, 2);

    let mut moved = ContentFixture::new();
    let visual = triangle_geometry(&mut moved);
    let hull = moved.geometry(vec![cube_hull_primitive()]);
    let group = moved.node("group");
    moved.translate(group, [0.0, 0.0, 2.0]);
    let wall = moved.mesh_node("wall", visual);
    let collision = moved.mesh_node("COL-wall", hull);
    moved.translate(collision, [0.0, 0.0, 1.0]);
    moved.children(group, &[wall, collision]);
    moved.roots(&[group]);

    let asset = packed(moved.build());

    assert_eq!(asset.node_colliders, vec![(3, 0)]);
    assert_eq!(asset.transformations[3].translate, [0.0, 0.0, 1.0]);
}

#[test]
fn a_collision_belongs_to_a_node_and_not_a_detail_level() {
    let mut fixture = ContentFixture::new();
    let visual = triangle_geometry(&mut fixture);
    let group = fixture.node("group");
    let low = fixture.mesh_node("wall", visual);
    let high = fixture.mesh_node("wall-50", visual);
    let hull = fixture.geometry(vec![cube_hull_primitive()]);
    let collision = fixture.mesh_node("COL-wall", hull);
    fixture.children(group, &[low, high, collision]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    assert_eq!(asset.meshes.len(), 1);
    assert_eq!(asset.details.len(), 2);
    assert_eq!(asset.node_meshes, vec![(2, 0)]);
    assert_eq!(asset.node_colliders, vec![(3, 0)]);
    assert_eq!(asset.collision_groups.len(), 1);
    assert_eq!(asset.collision_meshes.len(), 1);
}

fn second_material() -> Material {
    Material {
        base_color: [0.5; 4],
        ..content_material("second")
    }
}

fn packed_primitive(positions: &[[f32; 3]], indices: &[u32]) -> ModelAsset {
    let mut fixture = ContentFixture::new();
    let geometry = fixture.geometry(vec![content_primitive(positions, Some(indices), None)]);
    let node = fixture.mesh_node("mesh", geometry);
    fixture.roots(&[node]);
    packed(fixture.build())
}

fn uv_primitive(positions: &[[f32; 3]], uvs: &[[f32; 2]], indices: &[u32]) -> Primitive {
    Primitive {
        material: None,
        positions: positions.to_vec(),
        normals: Some(vec![[0.0, 1.0, 0.0]; positions.len()]),
        uv_sets: vec![UvSet {
            set: 0,
            uvs: uvs.to_vec(),
        }],
        indices: Some(indices.to_vec()),
    }
}

fn collided(visual: Vec<Primitive>, hulls: Vec<Primitive>) -> GeometryContent {
    let mut fixture = ContentFixture::new();
    let geometry = fixture.geometry(visual);
    let root = fixture.mesh_node("mesh", geometry);
    let geometry = fixture.geometry(hulls);
    let collider = fixture.mesh_node("COL-collider", geometry);
    fixture.children(root, &[collider]);
    fixture.roots(&[root]);
    fixture.build()
}

fn detail_lod(asset: &ModelAsset, detail: usize) -> MeshLodAsset {
    asset.details[detail]
        .lod
        .expect("the detail level has geometry")
}

fn meshlets_of(asset: &ModelAsset, detail: usize) -> &[MeshletAsset] {
    let lod = detail_lod(asset, detail);
    let first = lod.first_meshlet as usize;
    &asset.meshlets[first..first + lod.meshlet_count as usize]
}

fn strip_of(asset: &ModelAsset, meshlet: MeshletAsset) -> &[u8] {
    let first = meshlet.first_index as usize;
    &asset.indices[first..first + meshlet.triangle_count as usize + 2]
}

fn window_of(asset: &ModelAsset, meshlet: MeshletAsset) -> usize {
    strip_of(asset, meshlet)
        .iter()
        .copied()
        .max()
        .map_or(0, |largest| largest as usize + 1)
}

fn stored_position(asset: &ModelAsset, lod: MeshLodAsset, index: usize) -> [f32; 3] {
    asset.positions[index]
        .position
        .map(|component| f32::from(component) * lod.position_scale / 32767.0)
}

fn strip_triangles(strip: &[u8]) -> Vec<[u8; 3]> {
    let mut triangles = Vec::new();
    for (position, window) in strip.windows(3).enumerate() {
        let mut triangle = [window[0], window[1], window[2]];
        if position % 2 == 1 {
            triangle.swap(0, 1);
        }
        if triangle[0] != triangle[1] && triangle[1] != triangle[2] && triangle[0] != triangle[2] {
            triangles.push(triangle);
        }
    }
    triangles
}

fn detail_triangles(asset: &ModelAsset, detail: usize) -> Vec<[[f32; 3]; 3]> {
    let lod = detail_lod(asset, detail);
    let mut triangles = Vec::new();
    for meshlet in meshlets_of(asset, detail) {
        for triangle in strip_triangles(strip_of(asset, *meshlet)) {
            triangles.push(triangle.map(|index| {
                stored_position(
                    asset,
                    lod,
                    meshlet.first_vertex as usize + usize::from(index),
                )
            }));
        }
    }
    triangles
}

fn triangle_key(triangle: [[f32; 3]; 3]) -> [[i32; 3]; 3] {
    let mut key =
        triangle.map(|vertex| vertex.map(|component| (component * 1000.0).round() as i32));
    key.sort();
    key
}

fn triangle_keys(triangles: Vec<[[f32; 3]; 3]>) -> Vec<[[i32; 3]; 3]> {
    let mut keys: Vec<[[i32; 3]; 3]> = triangles.into_iter().map(triangle_key).collect();
    keys.sort();
    keys
}

fn cross(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {
    Vec3::from_array(left)
        .cross(Vec3::from_array(right))
        .to_array()
}

fn dot(left: [f32; 3], right: [f32; 3]) -> f32 {
    Vec3::from_array(left).dot(Vec3::from_array(right))
}

fn distance(left: [f32; 3], right: [f32; 3]) -> f32 {
    length(difference(left, right))
}

fn grid(
    columns: usize,
    rows: usize,
    point: impl Fn(usize, usize) -> [f32; 3],
) -> (Vec<[f32; 3]>, Vec<u32>) {
    let mut positions = Vec::new();
    for row in 0..=rows {
        for column in 0..=columns {
            positions.push(point(column, row));
        }
    }
    let corner = |column: usize, row: usize| (row * (columns + 1) + column) as u32;
    let mut indices = Vec::new();
    for row in 0..rows {
        for column in 0..columns {
            let first = corner(column, row);
            let second = corner(column + 1, row);
            let third = corner(column + 1, row + 1);
            let fourth = corner(column, row + 1);
            indices.extend_from_slice(&[first, second, third, first, third, fourth]);
        }
    }
    (positions, indices)
}

fn xor_triangles(count: usize) -> Vec<[u32; 3]> {
    let mut triangles = Vec::with_capacity(count);
    for first in 1u32..64 {
        for second in (first + 1)..64 {
            let third = first ^ second;
            if third > second {
                triangles.push([first - 1, second - 1, third - 1]);
            }
            if triangles.len() == count {
                return triangles;
            }
        }
    }
    triangles
}

fn fan(positions: &mut Vec<[f32; 3]>, triangles: u32, indices: &mut Vec<u32>) {
    positions.push([0.0, 0.0, 0.0]);
    for index in 0..triangles {
        let angle = std::f32::consts::TAU * index as f32 / triangles as f32;
        positions.push([0.5 * angle.cos(), 0.0, 0.5 * angle.sin()]);
    }
    for index in 0..triangles {
        indices.extend_from_slice(&[0, index + 1, (index + 1) % triangles + 1]);
    }
}

#[test]
fn strips_reconstruct_source_triangles() {
    let primitive = content_primitive(&PLANE_QUAD, Some(&PLANE_QUAD_INDICES), None);
    let expected = content_triangle_keys(std::slice::from_ref(&primitive));
    let mut fixture = ContentFixture::new();
    let geometry = fixture.geometry(vec![primitive]);
    let node = fixture.mesh_node("quad", geometry);
    fixture.roots(&[node]);

    let asset = packed(fixture.build());

    assert_eq!(asset.positions.len(), 4);
    assert_eq!(asset.attributes.len(), 4);
    for attributes in &asset.attributes {
        let tangent = oct_decode(attributes.tangent);
        assert!(
            (length(tangent) - 1.0).abs() < 1e-3,
            "tangent {tangent:?} is not unit"
        );
        assert!(attributes.bitangent_sign == 1 || attributes.bitangent_sign == -1);
    }
    assert_eq!(triangle_keys(detail_triangles(&asset, 0)), expected);
    assert!(asset.collision_vertices.is_empty());
    assert!(asset.collision_indices.is_empty());
}

#[test]
fn a_triangle_reconstructs_as_one_meshlet() {
    let primitive = content_primitive(&TRIANGLE, Some(&[0, 1, 2]), None);
    let expected = content_triangle_keys(std::slice::from_ref(&primitive));
    let mut fixture = ContentFixture::new();
    let geometry = fixture.geometry(vec![primitive]);
    let node = fixture.mesh_node("triangle", geometry);
    fixture.roots(&[node]);

    let asset = packed(fixture.build());

    assert_eq!(detail_lod(&asset, 0).meshlet_count, 1);
    assert_eq!(triangle_keys(detail_triangles(&asset, 0)), expected);
    assert!(asset.collision_indices.is_empty());
    assert!(asset.collision_vertices.is_empty());
}

#[test]
fn welded_vertices_are_merged() {
    const DUPLICATED: [[f32; 3]; 6] = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 0.0],
        [-1.0, 0.0, 0.0],
        [0.0, 0.0, -1.0],
    ];
    let primitive = content_primitive(&DUPLICATED, Some(&[0, 1, 2, 3, 4, 5]), None);
    let mut fixture = ContentFixture::new();
    let geometry = fixture.geometry(vec![primitive]);
    let node = fixture.mesh_node("duplicated", geometry);
    fixture.roots(&[node]);

    let asset = packed(fixture.build());

    let stored = meshlets_of(&asset, 0)
        .iter()
        .map(|meshlet| usize::from(meshlet.vertex_count))
        .sum::<usize>();
    assert_eq!(stored, 5, "the source vertex stored twice is not welded");
}

#[test]
fn strip_layout() {
    let asset = packed_primitive(&PLANE_QUAD, &PLANE_QUAD_INDICES);
    let meshlets = meshlets_of(&asset, 0);

    assert_eq!(meshlets.len(), 1);
    let meshlet = meshlets[0];
    let strip = strip_of(&asset, meshlet);
    assert_eq!(meshlet.triangle_count, 2);
    assert_eq!(strip.len(), 4);
    let window = window_of(&asset, meshlet);
    assert_eq!(window, 4);
    assert_eq!(
        meshlet.vertex_count as usize, window,
        "the stored vertex count is not the window"
    );
    assert_eq!(
        asset.positions.len() - meshlet.first_vertex as usize,
        window,
        "the window is the largest local index plus one"
    );
    assert!(strip.iter().all(|index| usize::from(*index) < window));

    let (positions, indices) = grid(13, 5, |column, row| {
        [column as f32 / 13.0, 0.0, row as f32 / 5.0]
    });
    let asset = packed_primitive(&positions, &indices);
    let meshlets = meshlets_of(&asset, 0);

    assert!(meshlets.len() > 1);
    assert_eq!(
        asset.indices.len(),
        meshlets
            .iter()
            .map(|meshlet| meshlet.triangle_count as usize + 2)
            .sum::<usize>(),
        "a strip does not hold its primitive count plus two bytes"
    );
    for pair in meshlets.windows(2) {
        assert_eq!(
            pair[0].first_index as usize + usize::from(pair[0].triangle_count) + 2,
            pair[1].first_index as usize,
            "two adjacent meshlet strips do not meet"
        );
    }
}

#[test]
fn meshlet_ranges_are_contiguous() {
    let mut fixture = ContentFixture::new();
    let second = fixture.material(second_material());
    let quad = content_primitive(&PLANE_QUAD, Some(&PLANE_QUAD_INDICES), Some(second));
    let triangle = content_primitive(&TRIANGLE, Some(&[0, 1, 2]), None);
    let geometry = fixture.geometry(vec![quad, triangle]);
    let node = fixture.mesh_node("mesh", geometry);
    fixture.roots(&[node]);

    let asset = packed(fixture.build());

    let lod = detail_lod(&asset, 0);
    assert_eq!(lod.first_meshlet, 0);
    assert_eq!(lod.meshlet_count, 2);
    let meshlets = meshlets_of(&asset, 0);
    assert_eq!(meshlets.len(), 2);
    assert_eq!(asset.meshlet_bounds.len(), asset.meshlets.len());
    assert_eq!(asset.materials.len(), 2);
    assert_eq!(meshlets[0].material_index, 0);
    assert_eq!(meshlets[1].material_index, 1);
    for pair in meshlets.windows(2) {
        let window = window_of(&asset, pair[0]);
        assert_eq!(
            pair[0].first_vertex as usize + window,
            pair[1].first_vertex as usize
        );
    }
}

#[test]
fn meshlet_limits() {
    let (positions, indices) = grid(13, 5, |column, row| {
        [column as f32 / 13.0, 0.0, row as f32 / 5.0]
    });
    assert_eq!(indices.len() / 3, 130);
    let primitive = content_primitive(&positions, Some(&indices), None);
    let expected = content_triangle_keys(std::slice::from_ref(&primitive));
    let asset = packed_primitive(&positions, &indices);

    for meshlet in meshlets_of(&asset, 0) {
        assert!(window_of(&asset, *meshlet) <= MAX_MESHLET_VERTICES);
        assert!(usize::from(meshlet.vertex_count) <= MAX_MESHLET_VERTICES);
        assert!(u32::from(meshlet.triangle_count) <= MAX_MESHLET_PRIMITIVES);
    }
    assert_eq!(triangle_keys(detail_triangles(&asset, 0)), expected);

    let meshlets = meshlets_of(&asset, 0);
    assert!(meshlets.len() > 1);
    for meshlet in meshlets {
        let window = window_of(&asset, *meshlet);
        assert!(
            window <= TARGET_MESHLET_VERTICES,
            "a meshlet of {window} vertices exceeds the 64-vertex target"
        );
        let triangles = strip_triangles(strip_of(&asset, *meshlet)).len();
        assert!(
            triangles <= TARGET_MESHLET_TRIANGLES,
            "a meshlet of {triangles} triangles exceeds the 126-triangle target"
        );
    }

    let triples = xor_triangles(126);
    let positions = (0..63u32)
        .map(|index| [(index % 7) as f32 / 6.0, 0.0, (index / 7) as f32 / 8.0])
        .collect::<Vec<_>>();
    let indices = triples.iter().flatten().copied().collect::<Vec<u32>>();
    let primitive = content_primitive(&positions, Some(&indices), None);
    let expected = content_triangle_keys(std::slice::from_ref(&primitive));
    let asset = packed_primitive(&positions, &indices);

    for meshlet in meshlets_of(&asset, 0) {
        assert!(window_of(&asset, *meshlet) <= MAX_MESHLET_VERTICES);
        assert!(
            u32::from(meshlet.triangle_count) <= MAX_MESHLET_PRIMITIVES,
            "a strip of {} primitives is not split",
            meshlet.triangle_count
        );
    }
    assert_eq!(triangle_keys(detail_triangles(&asset, 0)), expected);
    assert!(asset.positions.len() > 63);
}

#[test]
fn vertex_windows_are_disjoint() {
    let mut positions = Vec::new();
    let mut indices = Vec::new();
    fan(&mut positions, 130, &mut indices);
    let asset = packed_primitive(&positions, &indices);
    let meshlets = meshlets_of(&asset, 0);

    assert!(meshlets.len() > 1);
    let mut next = 0;
    for meshlet in meshlets {
        assert_eq!(meshlet.first_vertex as usize, next);
        next += window_of(&asset, *meshlet);
    }
    assert_eq!(next, asset.positions.len());

    let lod = detail_lod(&asset, 0);
    let copies = (0..asset.positions.len())
        .filter(|index| length(stored_position(&asset, lod, *index)) < 1e-6)
        .count();
    assert!(copies > 1, "the shared vertex is stored {copies} times");
}

fn face_normals(asset: &ModelAsset, lod: MeshLodAsset, meshlet: MeshletAsset) -> Vec<[f32; 3]> {
    let mut normals = Vec::new();
    for triangle in strip_triangles(strip_of(asset, meshlet)) {
        let positions = triangle.map(|index| {
            stored_position(
                asset,
                lod,
                meshlet.first_vertex as usize + usize::from(index),
            )
        });
        let normal = cross(
            difference(positions[1], positions[0]),
            difference(positions[2], positions[0]),
        );
        if length(normal) > 1e-6 {
            normals.push(normalized(normal));
        }
    }
    normals
}

struct DecodedBounds {
    center: [f32; 3],
    radius: f32,
    cone_apex: [f32; 3],
    cone_axis: [f32; 3],
    cone_cutoff: f32,
}

fn decoded_bounds(bounds: MeshletAssetBounds, mesh_bounds: MeshBoundsAsset) -> DecodedBounds {
    let unit = mesh_bounds.radius.max(1.0) / 32767.0;
    DecodedBounds {
        center: unpack_offset(mesh_bounds.center, bounds.center, unit),
        radius: f32::from(bounds.radius) * unit,
        cone_apex: unpack_offset(mesh_bounds.center, bounds.cone_apex, unit),
        cone_axis: oct_decode(bounds.cone_axis),
        cone_cutoff: f32::from(bounds.cone_cutoff) / 32767.0,
    }
}

fn unpack_offset(center: [f32; 3], packed: [i16; 3], unit: f32) -> [f32; 3] {
    [0, 1, 2].map(|axis| center[axis] + f32::from(packed[axis]) * unit)
}

fn decoded_sphere(asset: &ModelAsset, mesh: usize, bounds: MeshletAssetBounds) -> ([f32; 3], f32) {
    let decoded = decoded_bounds(bounds, asset.bounds[mesh]);
    (decoded.center, decoded.radius)
}

fn decoded_cone(
    asset: &ModelAsset,
    mesh: usize,
    bounds: MeshletAssetBounds,
) -> ([f32; 3], [f32; 3], f32) {
    let decoded = decoded_bounds(bounds, asset.bounds[mesh]);
    (decoded.cone_apex, decoded.cone_axis, decoded.cone_cutoff)
}

const BOUNDS_QUAD: [[f32; 3]; 4] = [
    [6.0, 0.0, 0.0],
    [-2.0, 0.0, 0.0],
    [2.0, 0.0, 4.0],
    [2.0, 0.0, -4.0],
];

#[test]
fn a_packed_bound_decodes_to_its_source() {
    let asset = packed_primitive(&BOUNDS_QUAD, &[0, 1, 2, 0, 2, 3]);
    let mesh_bounds = asset.bounds[0];
    assert_eq!(mesh_bounds.center, [2.0, 0.0, 0.0]);
    assert_eq!(mesh_bounds.radius, 4.0);
    assert_eq!(asset.meshlet_bounds.len(), 1);

    let decoded = decoded_bounds(asset.meshlet_bounds[0], mesh_bounds);
    let unit = mesh_bounds.radius.max(1.0) / 32767.0;

    let packed = asset.meshlet_bounds[0];
    assert_eq!(
        packed.center, [0; 3],
        "the meshlet centre is not the mesh centre"
    );
    assert_eq!(packed.radius, 32769, "the packed radius lost its gain");

    assert_eq!(
        decoded.center, mesh_bounds.center,
        "the restored centre is not the source centre"
    );
    assert!(
        decoded.radius >= mesh_bounds.radius,
        "the restored radius {} is below its source",
        decoded.radius
    );
    assert!(
        decoded.radius - mesh_bounds.radius <= 3.0 * unit,
        "the restored radius {} is above its source by more than three units",
        decoded.radius
    );
}

#[test]
fn a_primitive_without_a_surface_leaves_an_empty_level() {
    let asset = packed_primitive(&[[2.0, 0.0, 0.0]; 3], &[0, 1, 2]);
    assert!(asset.details[0].lod.is_none());
    assert!(asset.meshlets.is_empty());

    let mut fixture = ContentFixture::new();
    let geometry = fixture.geometry(vec![
        content_primitive(&[[2.0, 0.0, 0.0]; 3], Some(&[0, 1, 2]), None),
        content_primitive(&PLANE_QUAD, Some(&PLANE_QUAD_INDICES), None),
    ]);
    let node = fixture.mesh_node("mesh", geometry);
    fixture.roots(&[node]);

    let asset = packed(fixture.build());

    assert!(asset.details[0].lod.is_some());
    assert!(!asset.meshlets.is_empty());
}

#[test]
fn meshlet_bounds() {
    let asset = packed_primitive(&PLANE_QUAD, &PLANE_QUAD_INDICES);
    let lod = detail_lod(&asset, 0);
    let meshlet = meshlets_of(&asset, 0)[0];
    let flat = asset.meshlet_bounds[0];
    let (center, radius) = decoded_sphere(&asset, 0, flat);
    let (_, axis, cutoff) = decoded_cone(&asset, 0, flat);

    assert!((length(axis) - 1.0).abs() < 1e-4);
    for index in 0..window_of(&asset, meshlet) {
        let position = stored_position(&asset, lod, meshlet.first_vertex as usize + index);
        assert!(
            distance(center, position) <= radius + 1e-4,
            "{position:?} is outside the bounds sphere"
        );
    }
    let normals = face_normals(&asset, lod, meshlet);
    assert!(!normals.is_empty());
    for normal in &normals {
        assert!((dot(*normal, axis) - 1.0).abs() < 1e-3);
    }
    assert!(cutoff < 1e-2, "a flat meshlet has the narrowest cone");

    const OPPOSITE: [[f32; 3]; 6] = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        [1.0, 0.0, 0.0],
    ];
    let asset = packed_primitive(&OPPOSITE, &PLANE_QUAD_INDICES);
    assert_eq!(meshlets_of(&asset, 0).len(), 1);
    assert_eq!(
        asset.meshlet_bounds[0].cone_cutoff, 32767,
        "a cutoff of 1.0 marks an unused cone"
    );

    let (positions, indices) = grid(6, 6, |column, row| {
        let x = column as f32 / 5.0 - 0.5;
        let z = row as f32 / 5.0 - 0.5;
        [x, 0.2 * (x * x + z * z), z]
    });
    let asset = packed_primitive(&positions, &indices);
    let lod = detail_lod(&asset, 0);
    let first = lod.first_meshlet as usize;
    let meshlets = meshlets_of(&asset, 0);
    for (offset, meshlet) in meshlets.iter().enumerate() {
        let bounds = asset.meshlet_bounds[first + offset];
        let (center, radius) = decoded_sphere(&asset, 0, bounds);
        let (_, axis, cutoff) = decoded_cone(&asset, 0, bounds);
        assert!((length(axis) - 1.0).abs() < 1e-4);
        assert!((0.0..=1.0 + 1e-6).contains(&cutoff));
        for index in 0..window_of(&asset, *meshlet) {
            let position = stored_position(&asset, lod, meshlet.first_vertex as usize + index);
            assert!(distance(center, position) <= radius + 1e-4);
        }
        let normals = face_normals(&asset, lod, *meshlet);
        assert!(!normals.is_empty());
        let mindp = normals
            .iter()
            .map(|normal| dot(*normal, axis))
            .fold(1.0f32, f32::min);
        assert!(cutoff < 1.0, "a curved meshlet has a cone to test");
        let cosine = (1.0 - mindp * mindp).max(0.0).sqrt();
        assert!(
            cutoff <= cosine,
            "the cutoff {cutoff} is above the cosine {cosine} of the cone half-angle"
        );
        // The packer floors the cutoff, which costs at most one step, and the
        // reference cosine is rebuilt from i16 positions and an oct16 axis, up to
        // about 2/32767.
        assert!(
            cosine - cutoff < 4.0 / 32767.0,
            "the cutoff {cutoff} is far below the cosine {cosine} of the cone half-angle"
        );
    }
}

const SPREAD: [[f32; 3]; 3] = [[-3.0, 1.0, 5.0], [5.0, -2.0, 0.0], [0.0, 0.0, -3.0]];
const TINY: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [0.1, 0.0, 0.0], [0.0, 0.0, 0.1]];
const LARGE: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [40.0, 0.0, 0.0], [0.0, 0.0, 40.0]];
const UV_SPREAD: [[f32; 2]; 3] = [[0.0, 0.0], [7.0, 0.0], [0.0, 7.0]];
const MIRRORED_UVS: [[f32; 2]; 3] = [[0.0, 0.0], [1.0, 0.0], [0.0, -1.0]];
const TANGENT_POSITIONS: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]];
const SOURCE_NORMAL: [f32; 3] = [0.0, 1.0, 0.0];
const SOURCE_TANGENT: [f32; 3] = [0.0, 0.0, 1.0];
const FLAT_TRIANGLE: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];

fn is_power_of_two(value: f32) -> bool {
    value > 0.0 && value.to_bits() & 0x007f_ffff == 0
}

fn position_matches(position: [f32; 3], sources: &[[[f32; 3]; 3]], tolerance: f32) -> bool {
    sources.iter().any(|source| {
        source
            .iter()
            .any(|vertex| (0..3).all(|axis| (vertex[axis] - position[axis]).abs() <= tolerance))
    })
}

fn uv_matches(uv: [f32; 2], sources: &[[[f32; 2]; 3]], tolerance: f32) -> bool {
    sources.iter().any(|source| {
        source
            .iter()
            .any(|vertex| (0..2).all(|axis| (vertex[axis] - uv[axis]).abs() <= tolerance))
    })
}

#[test]
fn position_round_trip() {
    let asset = packed_primitive(&SPREAD, &[0, 1, 2]);
    let lod = detail_lod(&asset, 0);
    let tolerance = lod.position_scale / 32767.0;

    assert_eq!(lod.position_scale, 8.0);
    let stored = stored_vertices(&asset, 0);
    assert!(!stored.is_empty());
    for (position, _) in &stored {
        assert!(
            position_matches(*position, &[SPREAD], tolerance),
            "{position:?} is not within {tolerance} of a source position"
        );
    }
}

#[test]
fn uv_round_trip() {
    let mut fixture = ContentFixture::new();
    let geometry = fixture.geometry(vec![uv_primitive(&FLAT_TRIANGLE, &UV_SPREAD, &[0, 1, 2])]);
    let node = fixture.mesh_node("mesh", geometry);
    fixture.roots(&[node]);

    let asset = packed(fixture.build());

    let lod = detail_lod(&asset, 0);
    let tolerance = lod.uv_scale / 32767.0;

    assert_eq!(lod.uv_scale, 8.0);
    let stored = stored_vertices(&asset, 0);
    assert!(!stored.is_empty());
    for (_, uv) in &stored {
        assert!(
            uv_matches(*uv, &[UV_SPREAD], tolerance),
            "{uv:?} is not within {tolerance} of a source UV"
        );
    }
}

fn tangent_signs(asset: &ModelAsset) -> Vec<i8> {
    let mut signs = asset
        .attributes
        .iter()
        .map(|attributes| attributes.bitangent_sign)
        .collect::<Vec<_>>();
    signs.dedup();
    signs
}

#[test]
fn normal_tangent_round_trip() {
    let mut upright = ContentFixture::new();
    let geometry = upright.geometry(vec![uv_primitive(&TANGENT_POSITIONS, &UVS, &[0, 1, 2])]);
    let node = upright.mesh_node("mesh", geometry);
    upright.roots(&[node]);

    let mut mirrored = ContentFixture::new();
    let geometry = mirrored.geometry(vec![uv_primitive(
        &TANGENT_POSITIONS,
        &MIRRORED_UVS,
        &[0, 1, 2],
    )]);
    let node = mirrored.mesh_node("mesh", geometry);
    mirrored.roots(&[node]);

    let asset = packed(upright.build());
    let flipped = packed(mirrored.build());

    for asset in [&asset, &flipped] {
        for attributes in &asset.attributes {
            let normal = oct_decode(attributes.normal);
            let tangent = oct_decode(attributes.tangent);
            assert!((length(normal) - 1.0).abs() <= 1.0 / 32767.0);
            assert!((length(tangent) - 1.0).abs() <= 1.0 / 32767.0);
            for (axis, component) in normal.iter().enumerate() {
                assert!(
                    (component - SOURCE_NORMAL[axis]).abs() <= 2.0 / 32767.0,
                    "normal {normal:?} is not within 2/32767 of its source"
                );
            }
            for (axis, component) in tangent.iter().enumerate() {
                assert!(
                    (component - SOURCE_TANGENT[axis]).abs() <= 2.0 / 32767.0,
                    "tangent {tangent:?} is not within 2/32767 of its source"
                );
            }
            assert_eq!(attributes.bitangent_sign.abs(), 1);
        }
    }
    assert_eq!(tangent_signs(&asset), vec![1]);
    assert_eq!(tangent_signs(&flipped), vec![-1]);
}

#[test]
fn scale_is_per_detail_geometry() {
    let mut fixture = ContentFixture::new();
    let tiny = fixture.geometry(vec![content_primitive(&TINY, Some(&[0, 1, 2]), None)]);
    let spread = fixture.geometry(vec![
        content_primitive(&TRIANGLE, Some(&[0, 1, 2]), None),
        content_primitive(&SPREAD, Some(&[0, 1, 2]), None),
    ]);
    let large = fixture.geometry(vec![content_primitive(&LARGE, Some(&[0, 1, 2]), None)]);
    let group = fixture.node("group");
    let high = fixture.mesh_node("scaled-100", tiny);
    let middle = fixture.mesh_node("scaled-50", spread);
    let low = fixture.mesh_node("scaled", large);
    fixture.children(group, &[high, middle, low]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    let tiny = detail_lod(&asset, 0);
    let spread = detail_lod(&asset, 1);
    let large = detail_lod(&asset, 2);

    for lod in [tiny, spread, large] {
        assert!(is_power_of_two(lod.position_scale));
        assert!(lod.position_scale >= 1.0);
        assert!(is_power_of_two(lod.uv_scale));
        assert!(lod.uv_scale >= 1.0);
    }
    assert_eq!(tiny.position_scale, 1.0);
    assert_eq!(spread.position_scale, 8.0);
    assert_eq!(large.position_scale, 64.0);
    assert!(large.position_scale > spread.position_scale);
    assert!(spread.position_scale > tiny.position_scale);

    assert_eq!(meshlets_of(&asset, 1).len(), 2);
    let tolerance = spread.position_scale / 32767.0;
    for (position, _) in stored_vertices(&asset, 1) {
        assert!(
            position_matches(position, &[TRIANGLE, SPREAD], tolerance),
            "{position:?} is not within {tolerance} of a source position"
        );
    }
}

const CUBE: [[f32; 3]; 8] = [
    [0.0, 0.0, 0.0],
    [1.0, 0.0, 0.0],
    [1.0, 1.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, 0.0, 1.0],
    [1.0, 0.0, 1.0],
    [1.0, 1.0, 1.0],
    [0.0, 1.0, 1.0],
];

const CUBE_INDICES: [u32; 36] = [
    0, 3, 2, 0, 2, 1, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 3, 7, 6, 3, 6, 2, 0, 4, 7, 0, 7, 3, 1, 2,
    6, 1, 6, 5,
];

const DENTED_CUBE: [[f32; 3]; 9] = [
    [0.0, 0.0, 0.0],
    [1.0, 0.0, 0.0],
    [1.0, 1.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, 0.0, 1.0],
    [1.0, 0.0, 1.0],
    [1.0, 1.0, 1.0],
    [0.0, 1.0, 1.0],
    [0.5, 0.5, 0.2],
];

const DENTED_CUBE_INDICES: [u32; 42] = [
    4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 3, 7, 6, 3, 6, 2, 0, 4, 7, 0, 7, 3, 1, 2, 6, 1, 6, 5, 1, 0,
    8, 2, 1, 8, 3, 2, 8, 0, 3, 8,
];

const COPLANAR_QUAD: [[f32; 3]; 4] = [
    [0.0, 0.0, 0.0],
    [1.0, 0.0, 0.0],
    [1.0, 0.0, 1.0],
    [0.0, 0.0, 1.0],
];

fn hull_indices(asset: &ModelAsset, collision: CollisionMeshAsset) -> &[u16] {
    let first = collision.first_collision_index as usize;
    &asset.collision_indices[first..first + collision.collision_triangles as usize * 3]
}

fn hull_positions(asset: &ModelAsset, collision: CollisionMeshAsset) -> Vec<[f32; 3]> {
    let first = collision.first_collision_vertex as usize;
    let window = hull_indices(asset, collision)
        .iter()
        .map(|index| usize::from(*index) + 1)
        .max()
        .unwrap_or(0);
    asset.collision_vertices[first..first + window]
        .iter()
        .map(|vertex| vertex.position)
        .collect()
}

fn hull_window(asset: &ModelAsset, collision: CollisionMeshAsset) -> usize {
    hull_indices(asset, collision)
        .iter()
        .map(|index| usize::from(*index) + 1)
        .max()
        .unwrap_or(0)
}

fn hull_volume(asset: &ModelAsset, collision: CollisionMeshAsset) -> f32 {
    let first = collision.first_collision_vertex as usize;
    let mut total = 0.0f32;
    for triangle in hull_indices(asset, collision).as_chunks::<3>().0 {
        let [a, b, c] =
            triangle.map(|index| asset.collision_vertices[first + usize::from(index)].position);
        total += dot(a, cross(b, c));
    }
    total / 6.0
}

#[test]
fn concave_collision_becomes_convex() {
    let asset = packed(collided(
        vec![content_primitive(
            &PLANE_QUAD,
            Some(&PLANE_QUAD_INDICES),
            None,
        )],
        vec![content_primitive(
            &DENTED_CUBE,
            Some(&DENTED_CUBE_INDICES),
            None,
        )],
    ));

    assert_eq!(asset.collision_meshes.len(), 1);
    let collision = asset.collision_meshes[0];
    let positions = hull_positions(&asset, collision);
    assert_eq!(positions.len(), CUBE.len());
    assert_eq!(collision.collision_triangles, 12);
    for corner in CUBE {
        assert!(
            positions
                .iter()
                .any(|position| distance(*position, corner) < 1e-6),
            "the hull is missing the corner {corner:?}"
        );
    }
    assert!(
        !positions
            .iter()
            .any(|position| distance(*position, [0.5, 0.5, 0.2]) < 1e-6),
        "the dent vertex is on the hull"
    );
    let volume = hull_volume(&asset, collision);
    assert!((volume - 1.0).abs() < 1e-4, "the hull encloses {volume}");

    let flat = collided(
        vec![content_primitive(
            &PLANE_QUAD,
            Some(&PLANE_QUAD_INDICES),
            None,
        )],
        vec![content_primitive(&FLAT_TRIANGLE, Some(&[0, 1, 2]), None)],
    );
    let asset = packed(flat);
    assert!(asset.collision_meshes.is_empty(), "a flat hull is packed");
    assert!(asset.collision_vertices.is_empty());
    assert!(asset.collision_indices.is_empty());
    assert!(!asset.meshlets.is_empty(), "the visual geometry is gone");

    let coplanar = collided(
        vec![content_primitive(
            &PLANE_QUAD,
            Some(&PLANE_QUAD_INDICES),
            None,
        )],
        vec![content_primitive(
            &COPLANAR_QUAD,
            Some(&[0, 1, 2, 0, 2, 3]),
            None,
        )],
    );
    let asset = packed(coplanar);
    assert!(asset.collision_meshes.is_empty(), "a flat hull is packed");
    assert!(!asset.meshlets.is_empty(), "the visual geometry is gone");
}

#[test]
fn hull_layout() {
    let mut far = CUBE;
    for vertex in &mut far {
        vertex[0] += 10.0;
    }
    let asset = packed(collided(
        vec![content_primitive(
            &PLANE_QUAD,
            Some(&PLANE_QUAD_INDICES),
            None,
        )],
        vec![
            content_primitive(&CUBE, Some(&CUBE_INDICES), None),
            content_primitive(&far, Some(&CUBE_INDICES), None),
        ],
    ));

    assert_eq!(asset.collision_groups.len(), 1);
    assert_eq!(asset.collision_groups[0].first_collision_mesh, 0);
    assert_eq!(asset.collision_groups[0].collision_mesh_count, 2);
    assert_eq!(asset.collision_meshes.len(), 2);
    let mut next = 0;
    let mut triangles = 0;
    for collision in &asset.collision_meshes {
        assert_eq!(collision.first_collision_vertex as usize, next);
        let window = hull_window(&asset, *collision);
        assert_eq!(window, CUBE.len());
        assert_eq!(collision.collision_triangles, 12);
        assert_eq!(hull_indices(&asset, *collision).len(), 36);
        assert!(
            hull_indices(&asset, *collision)
                .iter()
                .all(|index| usize::from(*index) < window)
        );
        assert!(window < usize::from(u16::MAX));
        let volume = hull_volume(&asset, *collision);
        assert!(volume > 0.0, "the hull has volume {volume}");
        next += window;
        triangles += collision.collision_triangles as usize;
    }
    assert_eq!(next, asset.collision_vertices.len());
    assert_eq!(triangles * 3, asset.collision_indices.len());
}

#[test]
fn colliders_are_node_owned() {
    let mut fixture = ContentFixture::new();
    let high = fixture.geometry(vec![content_primitive(&TRIANGLE, Some(&[0, 1, 2]), None)]);
    let low = fixture.geometry(vec![content_primitive(
        &PLANE_QUAD,
        Some(&PLANE_QUAD_INDICES),
        None,
    )]);
    let hull = fixture.geometry(vec![content_primitive(&CUBE, Some(&CUBE_INDICES), None)]);
    let group = fixture.node("root");
    let collision = fixture.mesh_node("COL-wall", hull);
    let high = fixture.mesh_node("wall-50", high);
    let low = fixture.mesh_node("wall", low);
    fixture.children(group, &[collision, high, low]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    assert_eq!(asset.meshes.len(), 1);
    let mesh = asset.meshes[0];
    assert_eq!(mesh.first_detail, 0);
    assert_eq!(mesh.detail_count, 2);
    assert_eq!(asset.node_colliders, vec![(2, 0)]);
    assert_eq!(asset.collision_groups.len(), 1);
    assert_eq!(asset.collision_groups[0].first_collision_mesh, 0);
    assert_eq!(asset.collision_groups[0].collision_mesh_count, 1);
    assert_eq!(asset.collision_meshes.len(), 1);
    for detail in &asset.details {
        assert!(detail.lod.is_some());
    }

    let asset = packed_primitive(&PLANE_QUAD, &PLANE_QUAD_INDICES);
    assert!(asset.collision_groups.is_empty());
    assert!(asset.node_colliders.is_empty());
    assert!(asset.collision_meshes.is_empty());
    assert!(asset.collision_vertices.is_empty());
    assert!(asset.collision_indices.is_empty());

    let asset = packed(collided(
        vec![content_primitive(&TRIANGLE, Some(&[0, 1, 2]), None)],
        vec![
            content_primitive(&CUBE, Some(&CUBE_INDICES), None),
            content_primitive(&DENTED_CUBE, Some(&DENTED_CUBE_INDICES), None),
            content_primitive(&CUBE, Some(&CUBE_INDICES), None),
        ],
    ));
    assert_eq!(asset.collision_groups.len(), 1);
    assert_eq!(asset.collision_groups[0].first_collision_mesh, 0);
    assert_eq!(asset.collision_groups[0].collision_mesh_count, 3);
    assert_eq!(asset.collision_meshes.len(), 3);
    let windows = asset
        .collision_meshes
        .iter()
        .map(|collision| collision.first_collision_vertex)
        .collect::<Vec<_>>();
    assert!(
        windows.windows(2).all(|pair| pair[0] < pair[1]),
        "the hulls of one group are not contiguous: {windows:?}"
    );
}

fn ranged_content() -> GeometryContent {
    let mut far = CUBE;
    for vertex in &mut far {
        vertex[0] += 10.0;
    }
    let mut fixture = ContentFixture::new();
    let high = fixture.geometry(vec![content_primitive(
        &PLANE_QUAD,
        Some(&PLANE_QUAD_INDICES),
        None,
    )]);
    let low = fixture.geometry(vec![content_primitive(&TRIANGLE, Some(&[0, 1, 2]), None)]);
    let floor = fixture.geometry(vec![content_primitive(
        &PLANE_QUAD,
        Some(&PLANE_QUAD_INDICES),
        None,
    )]);
    let hull = fixture.geometry(vec![
        content_primitive(&CUBE, Some(&CUBE_INDICES), None),
        content_primitive(&far, Some(&CUBE_INDICES), None),
    ]);
    let a = fixture.node("A");
    let collision = fixture.mesh_node("COL-wall", hull);
    let high = fixture.mesh_node("wall-50", high);
    let low = fixture.mesh_node("wall", low);
    let floor = fixture.mesh_node("floor", floor);
    fixture.children(a, &[collision, high, low, floor]);
    let shared = fixture.geometry(vec![content_primitive(&TRIANGLE, Some(&[0, 1, 2]), None)]);
    let b = fixture.mesh_node("B", shared);
    fixture.roots(&[a, b]);
    fixture.build()
}

fn scene_content() -> GeometryContent {
    let mut fixture = ContentFixture::new();
    let wall = fixture.geometry(vec![content_primitive(
        &PLANE_QUAD,
        Some(&PLANE_QUAD_INDICES),
        None,
    )]);
    let floor = fixture.geometry(vec![content_primitive(&TRIANGLE, Some(&[0, 1, 2]), None)]);
    let group = fixture.node("group");
    let leaf = fixture.mesh_node("leaf", wall);
    let empty = fixture.node("empty");
    let double = fixture.mesh_node("double", floor);
    fixture.children(group, &[leaf, empty, double]);
    fixture.roots(&[group]);
    fixture.build()
}

fn covered_once(length: usize, ranges: &[(u32, u32)]) -> Vec<u32> {
    let mut covered = vec![0u32; length];
    for &(first, count) in ranges {
        let first = first as usize;
        let end = first + count as usize;
        assert!(
            end <= length,
            "a range ends at {end} and the array has {length}"
        );
        for slot in &mut covered[first..end] {
            *slot += 1;
        }
    }
    covered
}

fn assert_one_owner(asset: &ModelAsset) {
    let detail_ranges = asset
        .meshes
        .iter()
        .map(|mesh| (mesh.first_detail, mesh.detail_count))
        .collect::<Vec<_>>();
    let meshlet_ranges = asset
        .details
        .iter()
        .filter_map(|detail| detail.lod)
        .map(|lod| (lod.first_meshlet, lod.meshlet_count))
        .collect::<Vec<_>>();
    let collision_ranges = asset
        .collision_groups
        .iter()
        .map(|group| (group.first_collision_mesh, group.collision_mesh_count))
        .collect::<Vec<_>>();
    assert_eq!(
        covered_once(asset.details.len(), &detail_ranges),
        vec![1; asset.details.len()]
    );
    assert_eq!(
        covered_once(asset.meshlets.len(), &meshlet_ranges),
        vec![1; asset.meshlets.len()]
    );
    assert_eq!(
        covered_once(asset.collision_meshes.len(), &collision_ranges),
        vec![1; asset.collision_meshes.len()]
    );
    assert_eq!(asset.bounds.len(), asset.meshes.len());
    assert_eq!(asset.meshlet_bounds.len(), asset.meshlets.len());
}

#[test]
fn ranges_have_one_owner() {
    let asset = packed(ranged_content());

    assert_eq!(asset.meshes.len(), 3);
    assert_eq!(asset.details.len(), 4);

    let detail_ranges = asset
        .meshes
        .iter()
        .map(|mesh| (mesh.first_detail, mesh.detail_count))
        .collect::<Vec<_>>();
    assert_eq!(detail_ranges, vec![(0, 2), (2, 1), (3, 1)]);
    assert_eq!(
        covered_once(asset.details.len(), &detail_ranges),
        vec![1; 4]
    );

    let meshlet_ranges = asset
        .details
        .iter()
        .filter_map(|detail| detail.lod)
        .map(|lod| (lod.first_meshlet, lod.meshlet_count))
        .collect::<Vec<_>>();
    assert_eq!(meshlet_ranges.len(), 4);
    assert_eq!(
        covered_once(asset.meshlets.len(), &meshlet_ranges),
        vec![1; asset.meshlets.len()]
    );

    let collision_ranges = asset
        .collision_groups
        .iter()
        .map(|group| (group.first_collision_mesh, group.collision_mesh_count))
        .collect::<Vec<_>>();
    assert_eq!(collision_ranges, vec![(0, 2)]);
    assert_eq!(
        covered_once(asset.collision_meshes.len(), &collision_ranges),
        vec![1; asset.collision_meshes.len()]
    );
    assert_eq!(asset.node_colliders, vec![(2, 0)]);
    assert_eq!(asset.bounds.len(), asset.meshes.len());
    assert_eq!(asset.meshlet_bounds.len(), asset.meshlets.len());
    assert_one_owner(&asset);
}

#[test]
fn node_links_form_a_tree() {
    let asset = packed(scene_content());
    let none = NodeAsset::NONE;

    assert_eq!(asset.nodes.len(), 5);
    assert_eq!(
        (asset.nodes[0].first_child, asset.nodes[0].next_sibling),
        (1, none),
        "node 0 holds the scene root and no top-level sibling"
    );
    assert_eq!(
        (asset.nodes[1].first_child, asset.nodes[1].next_sibling),
        (2, none)
    );
    assert_eq!(
        (asset.nodes[2].first_child, asset.nodes[2].next_sibling),
        (none, 3)
    );
    assert_eq!(
        (asset.nodes[3].first_child, asset.nodes[3].next_sibling),
        (none, 4)
    );
    assert_eq!(
        (asset.nodes[4].first_child, asset.nodes[4].next_sibling),
        (none, none)
    );
    assert_eq!(
        asset.node_names,
        vec!["__ROOT__", "group", "leaf", "empty", "double"]
    );
    assert_eq!(asset.transformations.len(), 5);
    assert_eq!(asset.node_meshes, vec![(2, 0), (4, 1)]);

    let mut visits = vec![0u32; asset.nodes.len()];
    let mut pending = vec![0u32];
    while let Some(node) = pending.pop() {
        visits[node as usize] += 1;
        let mut sibling = asset.nodes[node as usize].first_child;
        while sibling != NodeAsset::NONE {
            pending.push(sibling);
            sibling = asset.nodes[sibling as usize].next_sibling;
        }
    }
    assert_eq!(visits, vec![1, 1, 1, 1, 1]);
}

#[test]
fn mesh_bounds_cover_all_details() {
    let near = content_primitive(&SPREAD, Some(&[0, 1, 2]), None);
    let far = content_primitive(&LARGE, Some(&[0, 1, 2]), None);
    let mut fixture = ContentFixture::new();
    let high = fixture.geometry(vec![near.clone()]);
    let low = fixture.geometry(vec![far.clone()]);
    let group = fixture.node("group");
    let high = fixture.mesh_node("bounded-50", high);
    let low = fixture.mesh_node("bounded", low);
    fixture.children(group, &[high, low]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    assert_eq!(asset.bounds.len(), 1);
    let bounds = asset.bounds[0];
    assert!(bounds.center.iter().all(|component| component.is_finite()));
    assert!(bounds.radius > 0.0);
    for primitive in [&near, &far] {
        for position in &primitive.positions {
            assert!(
                distance(bounds.center, *position) <= bounds.radius + 1e-3,
                "{position:?} is outside the bounds sphere of {:?} with radius {}",
                bounds.center,
                bounds.radius
            );
        }
    }
    assert!(
        bounds.radius > 10.0,
        "the bounds radius {} does not reach the far detail level",
        bounds.radius
    );
}

// ---------------------------------------------------------------------------
// The content processor: one model per child of the root node of the content.
// ---------------------------------------------------------------------------

const CONTENT_SOURCE: &str = "/models/thing.glb";

fn content_source() -> VfsPath {
    VfsPath::new(CONTENT_SOURCE).unwrap()
}

fn content_index<T>(value: usize) -> Index<T> {
    Index::new(u32::try_from(value).expect("the fixture has few items"))
}

/// The source scene of a test: its roots and their children, and the tables
/// the content carries beside them.
///
/// The nodes of a fixture are numbered as the content numbers them, so the
/// root node holds index 0 and the first node of the scene holds index 1.
struct ContentFixture {
    roots: Vec<NodeIndex>,
    nodes: Vec<Node>,
    geometries: Vec<Geometry>,
    materials: Vec<Material>,
    images: Vec<Image>,
}

impl ContentFixture {
    fn new() -> Self {
        Self {
            roots: Vec::new(),
            nodes: Vec::new(),
            geometries: Vec::new(),
            materials: Vec::new(),
            images: Vec::new(),
        }
    }

    fn node(&mut self, name: &str) -> NodeIndex {
        self.nodes.push(Node {
            name: name.to_owned(),
            translate: [0.0; 3],
            rotate: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            children: Vec::new(),
            geometry: None,
        });
        content_index(self.nodes.len())
    }

    fn mesh_node(&mut self, name: &str, geometry: GeometryIndex) -> NodeIndex {
        let node = self.node(name);
        let position = self.position(node);
        self.nodes[position].geometry = Some(geometry);
        node
    }

    fn children(&mut self, parent: NodeIndex, children: &[NodeIndex]) {
        let position = self.position(parent);
        self.nodes[position].children = children.to_vec();
    }

    fn roots(&mut self, roots: &[NodeIndex]) {
        self.roots = roots.to_vec();
    }

    fn translate(&mut self, node: NodeIndex, translate: [f32; 3]) {
        let position = self.position(node);
        self.nodes[position].translate = translate;
    }

    fn rotate(&mut self, node: NodeIndex, rotate: [f32; 4]) {
        let position = self.position(node);
        self.nodes[position].rotate = rotate;
    }

    fn scale(&mut self, node: NodeIndex, scale: [f32; 3]) {
        let position = self.position(node);
        self.nodes[position].scale = scale;
    }

    /// Returns the position of `node` in the nodes of the fixture, which follow
    /// the root node.
    fn position(&self, node: NodeIndex) -> usize {
        node.position() as usize - 1
    }

    fn geometry(&mut self, primitives: Vec<Primitive>) -> GeometryIndex {
        self.geometries.push(Geometry { primitives });
        content_index(self.geometries.len() - 1)
    }

    fn material(&mut self, material: Material) -> MaterialIndex {
        self.materials.push(material);
        content_index(self.materials.len() - 1)
    }

    fn image(&mut self, name: &str, data: ImageData) -> ImageIndex {
        self.images.push(Image {
            name: name.to_owned(),
            data,
        });
        content_index(self.images.len() - 1)
    }

    fn build(self) -> GeometryContent {
        let mut nodes = Vec::with_capacity(self.nodes.len() + 1);
        nodes.push(Node {
            name: ROOT_NAME.to_owned(),
            translate: [0.0; 3],
            rotate: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            children: self.roots,
            geometry: None,
        });
        nodes.extend(self.nodes);
        GeometryContent::assemble(
            content_source(),
            GeometryContentParts {
                nodes,
                geometries: self.geometries,
                materials: self.materials,
                images: self.images,
            },
        )
        .expect("the fixture content satisfies its laws")
    }
}

fn content_material(name: &str) -> Material {
    Material {
        name: name.to_owned(),
        base_color: [1.0; 4],
        metallic: 1.0,
        roughness: 1.0,
        emissive_color: [0.0; 3],
        emissive_power: 1.0,
        base_color_map: None,
        metallic_roughness_map: None,
        normal_map: None,
        occlusion_map: None,
        emissive_map: None,
    }
}

fn content_primitive(
    positions: &[[f32; 3]],
    indices: Option<&[u32]>,
    material: Option<MaterialIndex>,
) -> Primitive {
    Primitive {
        material,
        positions: positions.to_vec(),
        normals: Some(vec![[0.0, 1.0, 0.0]; positions.len()]),
        uv_sets: vec![UvSet {
            set: 0,
            uvs: positions
                .iter()
                .map(|position| [position[0], position[2]])
                .collect(),
        }],
        indices: indices.map(<[u32]>::to_vec),
    }
}

fn triangle_geometry(fixture: &mut ContentFixture) -> GeometryIndex {
    fixture.geometry(vec![content_primitive(&TRIANGLE, Some(&[0, 1, 2]), None)])
}

/// Returns a Vfs whose content root holds the Content Config that covers it.
fn config_vfs() -> Vfs {
    let source = Arc::new(MemorySource::new());
    let mut builder = Vfs::builder("assets-pipeline-tests", "assets-pipeline").unwrap();
    builder.mount(Mount {
        point: MountPoint::new("/").unwrap(),
        sources: vec![source],
    });
    let vfs = builder.build();
    vfs.save(
        &VfsPath::new("/content/assets.toml").unwrap(),
        b"version = 1",
    )
    .unwrap();
    vfs
}

fn dependencies(source: &VfsPath) -> DependencyContext {
    DependencyContext::new(
        Arc::new(ConfigChains::new(
            Arc::new(config_vfs()),
            VfsPath::new("/content").unwrap(),
        )),
        ConfigChain::new(
            ContentConfig::parse(VfsPath::new("/assets.toml").unwrap(), "version = 1").unwrap(),
        ),
        ProcessorRegistry::new(),
        source.clone(),
    )
}

fn process_content(content: GeometryContent) -> Result<ModelAsset, AssetProcessingError> {
    let mut dependencies = dependencies(content.source());
    ModelProcessor::new(ModelSettings::default()).process(content, &mut dependencies)
}

fn packed(content: GeometryContent) -> ModelAsset {
    process_content(content).expect("the content is processable")
}

fn process_root(content: GeometryContent, root: &str) -> Result<ModelAsset, AssetProcessingError> {
    let mut dependencies = dependencies(content.source());
    let settings = ModelSettings {
        root: Some(root.to_owned()),
        ..ModelSettings::default()
    };
    ModelProcessor::new(settings).process(content, &mut dependencies)
}

fn packed_root(content: GeometryContent, root: &str) -> ModelAsset {
    process_root(content, root).expect("the content is processable")
}

/// Returns `true` when `slot` holds a ref to a Subasset of its own Asset File.
fn is_subasset<A: Asset>(slot: &Option<AssetRef<A>>) -> bool {
    slot.as_ref().and_then(AssetRef::identity).is_some()
}

#[test]
fn a_root_name_cooks_the_subtree_of_that_name() {
    let mut fixture = ContentFixture::new();
    let geometry = triangle_geometry(&mut fixture);
    let first = fixture.mesh_node("A", geometry);
    let piece = fixture.node("B");
    let part = fixture.mesh_node("part", geometry);
    fixture.children(piece, &[part]);
    fixture.roots(&[first, piece]);

    let asset = packed_root(fixture.build(), "B");

    assert_eq!(asset.node_names, vec!["B", "part"]);
    assert_eq!(asset.node_meshes, vec![(1, 0)]);
    assert_eq!(asset.meshes.len(), 1);
}

#[test]
fn a_selected_root_moves_its_rotation_and_scale_onto_its_children() {
    let mut fixture = ContentFixture::new();
    let geometry = triangle_geometry(&mut fixture);
    let piece = fixture.node("piece");
    let part = fixture.mesh_node("part", geometry);
    fixture.children(piece, &[part]);
    fixture.translate(piece, [4.0, 5.0, 6.0]);
    fixture.rotate(piece, QUARTER_TURN_Y);
    fixture.scale(piece, [2.0, 2.0, 2.0]);
    fixture.translate(part, [1.0, 0.0, 0.0]);
    fixture.roots(&[piece]);

    let asset = packed_root(fixture.build(), "piece");

    assert_eq!(asset.node_names, vec!["piece", "part"]);
    let root = asset.transformations[0];
    assert_eq!(
        (root.translate, root.rotate, root.scale),
        ([0.0; 3], [0.0, 0.0, 0.0, 1.0], [1.0; 3]),
        "node 0 carries an identity transform"
    );
    let child = asset.transformations[1];
    assert!(
        length(difference(child.translate, [0.0, 0.0, -2.0])) < 1e-6,
        "the child keeps its place in the space of the root: {:?}",
        child.translate
    );
    assert!(
        glam::Quat::from_array(child.rotate)
            .dot(glam::Quat::from_array(QUARTER_TURN_Y))
            .abs()
            > 0.999_999,
        "the child does not keep the rotation of the root: {:?}",
        child.rotate
    );
    assert!(
        length(difference(child.scale, [2.0, 2.0, 2.0])) < 1e-6,
        "the child does not keep the scale of the root: {:?}",
        child.scale
    );
}

#[test]
fn a_rotation_below_a_non_uniform_scale_cooks_lossily() {
    let mut fixture = ContentFixture::new();
    let geometry = triangle_geometry(&mut fixture);
    let piece = fixture.node("piece");
    let part = fixture.mesh_node("part", geometry);
    fixture.children(piece, &[part]);
    fixture.scale(piece, [2.0, 1.0, 1.0]);
    fixture.rotate(part, QUARTER_TURN_Z);
    fixture.roots(&[piece]);

    capture_records();
    clear_records();

    let asset = packed_root(fixture.build(), "piece");

    assert_eq!(asset.node_names, vec!["piece", "part"]);
    let child = asset.transformations[1];
    assert!(
        length(difference(child.scale, [2.0, 1.0, 1.0])) < 1e-6,
        "the child does not keep the scale of the root: {:?}",
        child.scale
    );
    assert!(
        glam::Quat::from_array(child.rotate)
            .dot(glam::Quat::from_array(QUARTER_TURN_Z))
            .abs()
            > 0.999_999,
        "the child does not keep its own rotation: {:?}",
        child.rotate
    );
    assert!(
        records().iter().any(|record| record.contains("lossily")),
        "the cook does not report the lossy transform: {:?}",
        records()
    );
}

#[test]
fn the_name_of_the_unnamed_root_cooks_the_whole_scene() {
    let mut fixture = ContentFixture::new();
    let geometry = triangle_geometry(&mut fixture);
    let node = fixture.mesh_node("wall", geometry);
    fixture.roots(&[node]);
    let content = fixture.build();

    assert_eq!(
        packed_root(content.clone(), ROOT_NAME)
            .write_to_vec()
            .unwrap(),
        packed_bytes(content),
        "the name of the unnamed root and no name are one request"
    );
}

#[test]
fn an_unknown_root_name_fails() {
    let mut fixture = ContentFixture::new();
    let geometry = triangle_geometry(&mut fixture);
    let node = fixture.mesh_node("wall", geometry);
    fixture.roots(&[node]);

    let error = process_root(fixture.build(), "missing").unwrap_err();

    assert!(
        matches!(&error, AssetProcessingError::UnknownRoot { name } if name == "missing"),
        "{error:?}"
    );
}

#[test]
fn an_exact_root_name_wins_over_a_base_name() {
    let mut fixture = ContentFixture::new();
    let geometry = triangle_geometry(&mut fixture);
    let first = fixture.mesh_node("wall", geometry);
    let second = fixture.mesh_node("wall-50", geometry);
    fixture.roots(&[first, second]);

    let asset = packed_root(fixture.build(), "wall");

    assert_eq!(asset.node_names, vec!["wall"]);
}

#[test]
fn a_base_name_cooks_the_subtree_of_that_level() {
    let mut fixture = ContentFixture::new();
    let geometry = triangle_geometry(&mut fixture);
    let first = fixture.mesh_node("wall-50", geometry);
    let second = fixture.mesh_node("door", geometry);
    fixture.roots(&[first, second]);

    let asset = packed_root(fixture.build(), "wall");

    assert_eq!(asset.node_names, vec!["wall"]);
    assert_eq!(
        asset.meshes.len(),
        1,
        "the level is the only mesh of the Model"
    );
}

#[test]
fn an_ambiguous_root_name_fails() {
    let mut fixture = ContentFixture::new();
    let geometry = triangle_geometry(&mut fixture);
    let first = fixture.mesh_node("wall-50", geometry);
    let second = fixture.mesh_node("wall-100", geometry);
    fixture.roots(&[first, second]);

    let error = process_root(fixture.build(), "wall").unwrap_err();

    assert!(
        matches!(&error, AssetProcessingError::AmbiguousRoot { name } if name == "wall"),
        "{error:?}"
    );
}

#[test]
fn a_source_without_a_scene_root_fails() {
    let fixture = ContentFixture::new();

    let error = process_content(fixture.build()).unwrap_err();

    assert!(matches!(error, AssetProcessingError::Empty), "{error:?}");
}

#[test]
fn a_group_node_and_a_mesh_node_form_one_tree() {
    let mut fixture = ContentFixture::new();
    let geometry = triangle_geometry(&mut fixture);
    let group = fixture.node("group");
    let leaf = fixture.mesh_node("leaf", geometry);
    let empty = fixture.node("empty");
    fixture.children(group, &[leaf, empty]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    let model = &asset;
    assert_eq!(model.node_names, vec!["__ROOT__", "group", "leaf", "empty"]);
    assert_eq!(payload_children(model, 0), vec![1]);
    assert_eq!(model.node_meshes, vec![(2, 0)]);

    let mut visits = vec![0u32; model.nodes.len()];
    let mut pending = vec![0u32];
    while let Some(node) = pending.pop() {
        visits[node as usize] += 1;
        let mut sibling = model.nodes[node as usize].first_child;
        while sibling != NodeAsset::NONE {
            pending.push(sibling);
            sibling = model.nodes[sibling as usize].next_sibling;
        }
    }
    assert_eq!(visits, vec![1, 1, 1, 1]);
}

fn node_mesh(model: &ModelAsset, node: u32) -> Option<u32> {
    model
        .node_meshes
        .iter()
        .find(|&&(candidate, _)| candidate == node)
        .map(|&(_, mesh)| mesh)
}

fn node_collider(model: &ModelAsset, node: u32) -> Option<u32> {
    model
        .node_colliders
        .iter()
        .find(|&&(candidate, _)| candidate == node)
        .map(|&(_, collider)| collider)
}

fn payload_children(model: &ModelAsset, node: u32) -> Vec<u32> {
    let mut children = Vec::new();
    let mut sibling = model.nodes[node as usize].first_child;
    while sibling != NodeAsset::NONE {
        children.push(sibling);
        sibling = model.nodes[sibling as usize].next_sibling;
    }
    children
}

fn mesh_thresholds(asset: &ModelAsset, mesh: u32) -> Vec<u8> {
    let mesh = asset.meshes[mesh as usize];
    let first = mesh.first_detail as usize;
    asset.details[first..first + mesh.detail_count as usize]
        .iter()
        .map(|detail| detail.threshold.get())
        .collect()
}

#[test]
fn node_hierarchy_mirrors_content() {
    let mut fixture = ContentFixture::new();
    let high = triangle_geometry(&mut fixture);
    let low = triangle_geometry(&mut fixture);
    let hull = fixture.geometry(vec![cube_hull_primitive()]);
    let root = fixture.node("root");
    let child = fixture.node("child");
    let grandchild = fixture.mesh_node("grandchild", high);
    let owner = fixture.mesh_node("a-50", high);
    let member = fixture.mesh_node("a", low);
    let lone = fixture.mesh_node("wall-50", high);
    let collider = fixture.mesh_node("COL-wall", hull);
    fixture.translate(root, [1.0, 2.0, 3.0]);
    fixture.rotate(root, QUARTER_TURN_Y);
    fixture.scale(root, [2.0, 1.0, 0.5]);
    fixture.translate(child, [0.0, 1.0, 0.0]);
    fixture.rotate(child, [0.382_683_43, 0.0, 0.0, 0.923_879_5]);
    fixture.scale(child, [1.0, 3.0, 1.0]);
    fixture.translate(grandchild, [0.0, 0.0, 1.0]);
    fixture.rotate(grandchild, [0.0, 0.0, 0.258_819_05, 0.965_925_8]);
    fixture.scale(grandchild, [1.0, 1.0, 2.0]);
    fixture.translate(owner, [0.5, 0.0, 0.0]);
    fixture.rotate(owner, QUARTER_TURN_Y);
    fixture.scale(owner, [2.0, 2.0, 2.0]);
    fixture.translate(member, [0.5, 0.0, 0.0]);
    fixture.rotate(member, QUARTER_TURN_Y);
    fixture.scale(member, [2.0, 2.0, 2.0]);
    fixture.translate(lone, [0.0, 4.0, 0.0]);
    fixture.rotate(lone, [1.0, 0.0, 0.0, 0.0]);
    fixture.scale(lone, [1.0, 2.0, 3.0]);
    fixture.translate(collider, [0.0, 0.0, 7.0]);
    fixture.rotate(collider, QUARTER_TURN_Z);
    fixture.scale(collider, [0.5, 0.5, 0.5]);
    fixture.children(root, &[child, owner, member, lone, collider]);
    fixture.children(child, &[grandchild]);
    fixture.roots(&[root]);
    let content = fixture.build();

    let expected = [
        ("root", root),
        ("child", child),
        ("grandchild", grandchild),
        ("a", owner),
        ("wall", lone),
        ("COL-wall", collider),
    ];
    let transforms = expected.map(|(_, node)| {
        let node = content.node(node);
        NodeAssetTransform {
            translate: node.translate,
            rotate: node.rotate,
            scale: node.scale,
        }
    });

    let asset = packed(content);

    let model = &asset;
    let mut names = vec!["__ROOT__".to_owned()];
    names.extend(expected.iter().map(|(name, _)| (*name).to_owned()));
    assert_eq!(model.node_names, names);
    for (node, children) in [
        vec![1],
        vec![2, 4, 5, 6],
        vec![3],
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    ]
    .iter()
    .enumerate()
    {
        assert_eq!(
            payload_children(model, node as u32),
            *children,
            "node {node} does not hold its content children in source order"
        );
    }
    assert_eq!(
        (
            model.transformations[0].translate,
            model.transformations[0].rotate,
            model.transformations[0].scale,
        ),
        ([0.0; 3], [0.0, 0.0, 0.0, 1.0], [1.0; 3]),
        "node 0 does not carry an identity transform"
    );
    for (node, transform) in transforms.iter().enumerate() {
        let stored = &model.transformations[node + 1];
        assert_eq!(
            (stored.translate, stored.rotate, stored.scale),
            (transform.translate, transform.rotate, transform.scale),
            "the transform of node {} is not its content transform",
            node + 1
        );
    }
    assert!(node_mesh(model, 0).is_none());
    assert!(node_mesh(model, 1).is_none());
    assert!(node_mesh(model, 6).is_none());
    assert_eq!(node_collider(model, 6), Some(0));
    assert_eq!(
        mesh_thresholds(&asset, node_mesh(model, 4).unwrap()),
        vec![50, 0],
        "the folded pair is not one mesh of two levels"
    );
    assert_eq!(
        mesh_thresholds(&asset, node_mesh(model, 5).unwrap()),
        vec![50]
    );
    assert_eq!(
        mesh_thresholds(&asset, node_mesh(model, 3).unwrap()),
        vec![0]
    );
}

#[test]
fn missing_material_gets_a_default() {
    let mut fixture = ContentFixture::new();
    let geometry = triangle_geometry(&mut fixture);
    let node = fixture.mesh_node("plain", geometry);
    fixture.roots(&[node]);

    let asset = packed(fixture.build());

    assert_eq!(asset.materials.len(), 1);
    assert_eq!(
        asset.material_names,
        vec![String::from("thing_material_default")]
    );
    assert!(!asset.meshlets.is_empty());
    assert!(
        asset
            .meshlets
            .iter()
            .all(|meshlet| meshlet.material_index == 0),
        "a meshlet draws with a material other than the default"
    );
}

#[test]
fn one_mesh_two_nodes() {
    let mut fixture = ContentFixture::new();
    let geometry = triangle_geometry(&mut fixture);
    let group = fixture.node("group");
    let first = fixture.mesh_node("wall", geometry);
    let second = fixture.mesh_node("wall_front", geometry);
    fixture.children(group, &[first, second]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    assert_eq!(asset.meshes.len(), 1);
    assert_eq!(asset.node_meshes, vec![(2, 0), (3, 0)]);
}

#[test]
fn a_translated_node_does_not_bake() {
    let mut fixture = ContentFixture::new();
    let geometry = triangle_geometry(&mut fixture);
    let group = fixture.node("group");
    let first = fixture.mesh_node("wall", geometry);
    let second = fixture.mesh_node("wall_front", geometry);
    fixture.translate(second, [10.0, 0.0, 0.0]);
    fixture.children(group, &[first, second]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    assert_eq!(asset.meshes.len(), 1);
    let model = &asset;
    assert_eq!(model.transformations[2].translate, [0.0, 0.0, 0.0]);
    assert_eq!(model.transformations[3].translate, [10.0, 0.0, 0.0]);
    let lod = detail_lod(&asset, 0);
    let tolerance = lod.position_scale / 32767.0;
    for meshlet in meshlets_of(&asset, 0) {
        for offset in 0..window_of(&asset, *meshlet) {
            let position = stored_position(&asset, lod, meshlet.first_vertex as usize + offset);
            assert!(
                position_matches(position, &[TRIANGLE], tolerance),
                "{position:?} is not a source position"
            );
        }
    }
}

#[test]
fn levels_fold_into_one_node() {
    let mut fixture = ContentFixture::new();
    let high_geometry = triangle_geometry(&mut fixture);
    let low_geometry = triangle_geometry(&mut fixture);
    let group = fixture.node("group");
    let high = fixture.mesh_node("a-50", high_geometry);
    let low = fixture.mesh_node("a", low_geometry);
    fixture.children(group, &[high, low]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    assert_eq!(
        asset
            .details
            .iter()
            .map(|detail| detail.threshold.get())
            .collect::<Vec<_>>(),
        vec![50, 0]
    );
    assert!(asset.details.iter().all(|detail| detail.lod.is_some()));
    assert_eq!(asset.meshes.len(), 1);
    let model = &asset;
    assert_eq!(model.node_names, vec!["__ROOT__", "group", "a"]);
    assert_eq!(model.node_meshes, vec![(2, 0)]);
}

#[test]
fn an_empty_level_is_legal_only_last() {
    let mut accepted = ContentFixture::new();
    let high_geometry = triangle_geometry(&mut accepted);
    let empty_geometry = accepted.geometry(vec![content_primitive(&TRIANGLE, Some(&[]), None)]);
    let group = accepted.node("group");
    let high = accepted.mesh_node("a-50", high_geometry);
    let low = accepted.mesh_node("a", empty_geometry);
    accepted.children(group, &[high, low]);
    accepted.roots(&[group]);

    let asset = packed(accepted.build());

    assert_eq!(asset.details.len(), 2);
    assert_eq!(asset.details[0].threshold.get(), 50);
    assert!(asset.details[0].lod.is_some());
    assert_eq!(asset.details[1].threshold.get(), 0);
    assert!(asset.details[1].lod.is_none());

    let mut dropped = ContentFixture::new();
    let empty_geometry = dropped.geometry(Vec::new());
    let high_geometry = triangle_geometry(&mut dropped);
    let group = dropped.node("group");
    let high = dropped.mesh_node("a-50", empty_geometry);
    let low = dropped.mesh_node("a", high_geometry);
    dropped.children(group, &[high, low]);
    dropped.roots(&[group]);

    let asset = packed(dropped.build());

    assert_eq!(asset.details.len(), 1);
    assert_eq!(asset.details[0].threshold.get(), 0);
    assert!(asset.details[0].lod.is_some());
}

#[test]
fn two_members_with_one_threshold_keep_one() {
    let mut fixture = ContentFixture::new();
    let first_geometry = triangle_geometry(&mut fixture);
    let second_geometry = triangle_geometry(&mut fixture);
    let group = fixture.node("group");
    let first = fixture.mesh_node("a-50", first_geometry);
    let second = fixture.mesh_node("a-050", second_geometry);
    fixture.children(group, &[first, second]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    assert_eq!(asset.details.len(), 1);
    assert_eq!(asset.details[0].threshold.get(), 50);
    assert_eq!(asset.node_names, vec!["__ROOT__", "group", "a"]);
}

#[test]
fn a_folded_member_with_another_transform_is_dropped() {
    let mut fixture = ContentFixture::new();
    let low_geometry = triangle_geometry(&mut fixture);
    let high_geometry = triangle_geometry(&mut fixture);
    let group = fixture.node("group");
    let low = fixture.mesh_node("a", low_geometry);
    let high = fixture.mesh_node("a-50", high_geometry);
    fixture.translate(high, [0.0, 1.0, 0.0]);
    fixture.children(group, &[low, high]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    assert_eq!(asset.details.len(), 1);
    assert_eq!(asset.details[0].threshold.get(), 50);
    assert_eq!(asset.node_names, vec!["__ROOT__", "group", "a"]);
}

#[test]
fn a_folded_member_with_children_is_dropped() {
    let mut fixture = ContentFixture::new();
    let low_geometry = triangle_geometry(&mut fixture);
    let high_geometry = triangle_geometry(&mut fixture);
    let group = fixture.node("group");
    let low = fixture.mesh_node("a", low_geometry);
    let child = fixture.node("child");
    fixture.children(low, &[child]);
    let high = fixture.mesh_node("a-50", high_geometry);
    fixture.children(group, &[low, high]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    assert_eq!(asset.details.len(), 1);
    assert_eq!(asset.details[0].threshold.get(), 50);
    assert_eq!(asset.node_names, vec!["__ROOT__", "group", "a"]);
}

#[test]
fn authored_levels_only() {
    let mut fixture = ContentFixture::new();
    let geometry = triangle_geometry(&mut fixture);
    let node = fixture.mesh_node("wall", geometry);
    fixture.roots(&[node]);

    let asset = packed(fixture.build());

    assert_eq!(asset.details.len(), 1);
    assert_eq!(asset.details[0].threshold.get(), 0);
    assert!(asset.details[0].lod.is_some());
}

fn packed_bytes(content: GeometryContent) -> Vec<u8> {
    packed(content).write_to_vec().unwrap()
}

fn content_triangle_keys(primitives: &[Primitive]) -> Vec<[[i32; 3]; 3]> {
    let mut triangles = Vec::new();
    for primitive in primitives {
        let count = primitive
            .indices
            .as_ref()
            .map_or(primitive.positions.len(), Vec::len);
        for triangle in 0..count / 3 {
            triangles.push([0, 1, 2].map(|corner| {
                let index = match &primitive.indices {
                    Some(indices) => indices[triangle * 3 + corner] as usize,
                    None => triangle * 3 + corner,
                };
                primitive.positions[index]
            }));
        }
    }
    triangle_keys(triangles)
}

#[test]
fn import_is_deterministic() {
    let mut fixture = ContentFixture::new();
    let image = fixture.image("albedo", ImageData::Embedded(png()));
    let painted = fixture.material(Material {
        base_color_map: Some(image),
        ..content_material("painted")
    });
    let geometry = fixture.geometry(vec![
        content_primitive(&PLANE_QUAD, Some(&PLANE_QUAD_INDICES), Some(painted)),
        content_primitive(&TRIANGLE, Some(&[0, 1, 2]), None),
    ]);
    let node = fixture.mesh_node("mesh", geometry);
    fixture.roots(&[node]);
    let content = fixture.build();

    assert_eq!(packed_bytes(content.clone()), packed_bytes(content));
}

#[test]
fn sequential_indices_pack_like_an_index_list() {
    let content_with = |indices: Option<&[u32]>| {
        let mut fixture = ContentFixture::new();
        let geometry = fixture.geometry(vec![content_primitive(&PLANE_QUAD, indices, None)]);
        let node = fixture.mesh_node("quad", geometry);
        fixture.roots(&[node]);
        fixture.build()
    };

    let implicit = packed_bytes(content_with(None));
    let explicit = packed_bytes(content_with(Some(&PLANE_QUAD_INDICES)));

    assert_eq!(implicit, explicit);
}

fn stored_normal_at(asset: &ModelAsset, position: [f32; 3]) -> [f32; 3] {
    let lod = detail_lod(asset, 0);
    let tolerance = 2.0 * lod.position_scale / 32767.0;
    let mut found = None;
    for meshlet in meshlets_of(asset, 0) {
        for offset in 0..window_of(asset, *meshlet) {
            let index = meshlet.first_vertex as usize + offset;
            if distance(stored_position(asset, lod, index), position) <= tolerance {
                assert!(found.is_none(), "the position {position:?} is stored once");
                found = Some(oct_decode(asset.attributes[index].normal));
            }
        }
    }
    found.unwrap_or_else(|| panic!("the position {position:?} is stored"))
}

fn assert_normal(asset: &ModelAsset, position: [f32; 3], expected: [f32; 3]) {
    let normal = stored_normal_at(asset, position);
    assert!(
        (length(normal) - 1.0).abs() <= 1.0 / 32767.0,
        "the stored normal {normal:?} of {position:?} is not a unit vector"
    );
    assert!(
        (0..3).all(|axis| (normal[axis] - expected[axis]).abs() <= 2.0 / 32767.0),
        "the stored normal {normal:?} of {position:?} is not {expected:?}"
    );
}

#[test]
fn missing_normals_are_computed() {
    const FLAT: [[f32; 3]; 4] = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
    ];
    let mut fixture = ContentFixture::new();
    let mut flat = content_primitive(&FLAT, Some(&[0, 1, 2, 0, 2, 3]), None);
    flat.normals = None;
    let geometry = fixture.geometry(vec![flat]);
    let node = fixture.mesh_node("flat", geometry);
    fixture.roots(&[node]);

    let content = fixture.build();
    assert_eq!(packed_bytes(content.clone()), packed_bytes(content.clone()));
    let asset = packed(content);

    assert_eq!(asset.attributes.len(), FLAT.len());
    for position in FLAT {
        assert_normal(&asset, position, [0.0, -1.0, 0.0]);
        assert!(
            dot(stored_normal_at(&asset, position), [0.0, 1.0, 0.0]) < 0.5,
            "the normal of {position:?} is the old fixed axis"
        );
    }

    const BENT: [[f32; 3]; 5] = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0, 1.0, 0.0],
        [1.0, 0.1, 1.0],
    ];
    let mut fixture = ContentFixture::new();
    let mut bent = content_primitive(&BENT, Some(&[0, 1, 2, 0, 3, 4]), None);
    bent.normals = None;
    let geometry = fixture.geometry(vec![bent]);
    let node = fixture.mesh_node("bent", geometry);
    fixture.roots(&[node]);

    let asset = packed(fixture.build());

    let first = [0.0, -1.0, 0.0];
    let second = cross(BENT[3], BENT[4]);
    assert_normal(
        &asset,
        BENT[0],
        normalized([
            first[0] + second[0],
            first[1] + second[1],
            first[2] + second[2],
        ]),
    );
    assert_normal(&asset, BENT[1], first);
    assert_normal(&asset, BENT[2], first);
    assert_normal(&asset, BENT[3], normalized(second));
    assert_normal(&asset, BENT[4], normalized(second));
}

#[test]
fn source_normals_are_kept_byte_for_byte() {
    const NORMALS: [[f32; 3]; 3] = [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]];
    const ENCODED: [[i16; 2]; 3] = [[0, 32767], [32767, 0], [32767, 32767]];
    let mut fixture = ContentFixture::new();
    let mut primitive = content_primitive(&TRIANGLE, Some(&[0, 1, 2]), None);
    primitive.normals = Some(NORMALS.to_vec());
    let geometry = fixture.geometry(vec![primitive]);
    let node = fixture.mesh_node("authored", geometry);
    fixture.roots(&[node]);

    let asset = packed(fixture.build());
    let lod = detail_lod(&asset, 0);
    let tolerance = 2.0 * lod.position_scale / 32767.0;

    assert_eq!(asset.attributes.len(), TRIANGLE.len());
    for meshlet in meshlets_of(&asset, 0) {
        for offset in 0..window_of(&asset, *meshlet) {
            let index = meshlet.first_vertex as usize + offset;
            let position = stored_position(&asset, lod, index);
            let source = TRIANGLE
                .iter()
                .position(|vertex| distance(*vertex, position) <= tolerance)
                .expect("the stored vertex comes from the source");
            assert_eq!(asset.attributes[index].normal, ENCODED[source]);
        }
    }
}

#[test]
fn uv_set_zero_is_the_one_used() {
    let mut fixture = ContentFixture::new();
    let mut primitive = content_primitive(&TRIANGLE, Some(&[0, 1, 2]), None);
    primitive.uv_sets = vec![
        UvSet {
            set: 0,
            uvs: UVS.to_vec(),
        },
        UvSet {
            set: 1,
            uvs: vec![[0.5, 0.5], [0.25, 0.25], [0.125, 0.125]],
        },
    ];
    let geometry = fixture.geometry(vec![primitive]);
    let node = fixture.mesh_node("mapped", geometry);
    fixture.roots(&[node]);

    let asset = packed(fixture.build());
    let lod = detail_lod(&asset, 0);
    let tolerance = lod.uv_scale / 32767.0;
    let stored = stored_vertices(&asset, 0);

    assert_eq!(stored.len(), UVS.len());
    for (_, uv) in stored {
        assert!(
            uv_matches(uv, &[UVS], tolerance),
            "the stored uv {uv:?} is not from uv set zero"
        );
    }
}

#[test]
fn a_primitive_with_only_set_one_draws_that_set() {
    let uvs = [[0.5, 0.5], [0.25, 0.25], [0.125, 0.125]];
    let mut fixture = ContentFixture::new();
    let mut primitive = content_primitive(&TRIANGLE, Some(&[0, 1, 2]), None);
    primitive.uv_sets = vec![UvSet {
        set: 1,
        uvs: uvs.to_vec(),
    }];
    let geometry = fixture.geometry(vec![primitive]);
    let node = fixture.mesh_node("second", geometry);
    fixture.roots(&[node]);

    let asset = packed(fixture.build());
    let lod = detail_lod(&asset, 0);
    let tolerance = lod.uv_scale / 32767.0;
    let stored = stored_vertices(&asset, 0);

    assert_eq!(stored.len(), TRIANGLE.len());
    for (_, uv) in stored {
        assert!(
            uv_matches(uv, &[uvs], tolerance),
            "the stored uv {uv:?} is not from uv set one"
        );
    }
}

#[test]
fn strips_rebuild_every_source_triangle() {
    let (positions, indices) = grid(4, 4, |column, row| [column as f32, 0.0, row as f32]);
    let primitive = content_primitive(&positions, Some(&indices), None);
    let expected = content_triangle_keys(std::slice::from_ref(&primitive));
    let mut fixture = ContentFixture::new();
    let geometry = fixture.geometry(vec![primitive]);
    let node = fixture.mesh_node("grid", geometry);
    fixture.roots(&[node]);

    let asset = packed(fixture.build());

    assert_eq!(expected.len(), 32);
    assert_eq!(triangle_keys(detail_triangles(&asset, 0)), expected);
}

fn cube_hull_primitive() -> Primitive {
    content_primitive(&CUBE, Some(&CUBE_INDICES), None)
}

#[test]
fn two_nodes_on_one_collision_object_share_one_group() {
    let mut fixture = ContentFixture::new();
    let visual = triangle_geometry(&mut fixture);
    let hull = fixture.geometry(vec![cube_hull_primitive()]);
    let group = fixture.node("group");
    let wall = fixture.mesh_node("wall", visual);
    let first = fixture.mesh_node("COL-wall-a", hull);
    let second = fixture.mesh_node("COL-wall-b", hull);
    fixture.translate(second, [10.0, 0.0, 0.0]);
    fixture.children(group, &[wall, first, second]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    assert_eq!(asset.collision_groups.len(), 1);
    assert_eq!(asset.collision_groups[0].collision_mesh_count, 1);
    assert_eq!(asset.collision_meshes.len(), 1);
    assert_eq!(asset.node_colliders, vec![(3, 0), (4, 0)]);
    let positions = hull_positions(&asset, asset.collision_meshes[0]);
    for corner in CUBE {
        assert!(
            positions
                .iter()
                .any(|position| distance(*position, corner) < 1e-6),
            "the hull is not in the space of the first node that carries it"
        );
    }
}

#[test]
fn a_collision_object_selected_as_a_root_keeps_no_collider() {
    let mut fixture = ContentFixture::new();
    let hull = fixture.geometry(vec![cube_hull_primitive()]);
    let root = fixture.mesh_node("COL-wall", hull);
    fixture.roots(&[root]);

    let asset = packed_root(fixture.build(), "COL-wall");

    assert_eq!(asset.node_names, vec!["COL-wall"]);
    assert_eq!(asset.node_meshes, vec![(0, 0)]);
    assert!(asset.node_colliders.is_empty());
    assert!(asset.collision_groups.is_empty());
    assert!(asset.collision_meshes.is_empty());
    assert!(!asset.meshlets.is_empty());
}

#[test]
fn a_collision_object_below_node_zero_keeps_its_collider() {
    let mut fixture = ContentFixture::new();
    let hull = fixture.geometry(vec![cube_hull_primitive()]);
    let root = fixture.mesh_node("COL-wall", hull);
    fixture.roots(&[root]);

    let asset = packed(fixture.build());

    assert_eq!(asset.node_names, vec!["__ROOT__", "COL-wall"]);
    assert!(asset.node_meshes.is_empty());
    assert_eq!(asset.node_colliders, vec![(1, 0)]);
    assert_eq!(asset.collision_groups.len(), 1);
    assert_eq!(asset.collision_meshes.len(), 1);
}

#[test]
fn a_collision_object_with_children_is_dropped() {
    let mut fixture = ContentFixture::new();
    let visual = triangle_geometry(&mut fixture);
    let hull = fixture.geometry(vec![cube_hull_primitive()]);
    let group = fixture.node("group");
    let wall = fixture.mesh_node("wall", visual);
    let collision = fixture.mesh_node("COL-wall", hull);
    let child = fixture.node("child");
    fixture.children(collision, &[child]);
    fixture.children(group, &[wall, collision]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    assert_eq!(asset.node_meshes, vec![(2, 0)]);
    assert!(asset.node_colliders.is_empty());
    assert!(asset.collision_groups.is_empty());
    assert!(asset.collision_meshes.is_empty());
    assert!(!asset.meshlets.is_empty());
}

#[test]
fn a_collision_object_without_a_mesh_is_dropped() {
    let mut fixture = ContentFixture::new();
    let visual = triangle_geometry(&mut fixture);
    let group = fixture.node("group");
    let wall = fixture.mesh_node("wall", visual);
    let collision = fixture.node("COL-wall");
    fixture.children(group, &[wall, collision]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    assert_eq!(asset.node_meshes, vec![(2, 0)]);
    assert!(asset.node_colliders.is_empty());
    assert!(asset.collision_groups.is_empty());
    assert!(asset.collision_meshes.is_empty());
    assert!(!asset.meshlets.is_empty());
}

#[test]
fn a_collision_object_without_triangles_is_dropped() {
    let mut fixture = ContentFixture::new();
    let visual = triangle_geometry(&mut fixture);
    let group = fixture.node("group");
    let wall = fixture.mesh_node("wall", visual);
    let empty = fixture.geometry(Vec::new());
    let collision = fixture.mesh_node("COL-wall", empty);
    fixture.children(group, &[wall, collision]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    assert_eq!(asset.node_meshes, vec![(2, 0)]);
    assert!(asset.node_colliders.is_empty());
    assert!(asset.collision_groups.is_empty());
    assert!(asset.collision_meshes.is_empty());
    assert!(!asset.meshlets.is_empty());
}

#[test]
fn one_hull_per_primitive() {
    let mut far = CUBE;
    for vertex in &mut far {
        vertex[0] += 10.0;
    }
    let mut fixture = ContentFixture::new();
    let visual = triangle_geometry(&mut fixture);
    let hull = fixture.geometry(vec![
        cube_hull_primitive(),
        content_primitive(&DENTED_CUBE, Some(&DENTED_CUBE_INDICES), None),
        content_primitive(&far, Some(&CUBE_INDICES), None),
    ]);
    let group = fixture.node("group");
    let wall = fixture.mesh_node("wall", visual);
    let collision = fixture.mesh_node("COL-wall", hull);
    fixture.children(group, &[wall, collision]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    assert_eq!(asset.node_colliders, vec![(3, 0)]);
    assert_eq!(asset.collision_groups.len(), 1);
    assert_eq!(asset.collision_groups[0].first_collision_mesh, 0);
    assert_eq!(asset.collision_groups[0].collision_mesh_count, 3);
    assert_eq!(asset.collision_meshes.len(), 3);
    let mut next = 0;
    let mut triangles = 0;
    for collision in &asset.collision_meshes {
        assert_eq!(collision.first_collision_vertex as usize, next);
        let window = hull_window(&asset, *collision);
        assert_eq!(window, CUBE.len());
        assert_eq!(collision.collision_triangles, 12);
        assert!(
            hull_indices(&asset, *collision)
                .iter()
                .all(|index| usize::from(*index) < window)
        );
        let volume = hull_volume(&asset, *collision);
        assert!(volume > 0.0, "the hull has volume {volume}");
        next += window;
        triangles += collision.collision_triangles as usize;
    }
    assert_eq!(next, asset.collision_vertices.len());
    assert_eq!(triangles * 3, asset.collision_indices.len());
}

#[test]
fn collision_names() {
    let mut fixture = ContentFixture::new();
    let visual = triangle_geometry(&mut fixture);
    let hull = fixture.geometry(vec![cube_hull_primitive()]);
    let group = fixture.node("group");
    let wall = fixture.mesh_node("wall", visual);
    let collision = fixture.mesh_node("COL-wall", hull);
    fixture.children(group, &[wall, collision]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    assert_eq!(asset.meshes.len(), 1);
    let model = &asset;
    assert_eq!(
        model.node_names,
        vec!["__ROOT__", "group", "wall", "COL-wall"]
    );
    assert_eq!(model.node_meshes, vec![(2, 0)]);
    assert_eq!(model.node_colliders, vec![(3, 0)]);

    let mut plain = ContentFixture::new();
    let hull = plain.geometry(vec![cube_hull_primitive()]);
    let node = plain.mesh_node("wall", hull);
    plain.roots(&[node]);

    let asset = packed(plain.build());

    assert!(asset.collision_groups.is_empty());
    assert!(asset.collision_meshes.is_empty());
    assert!(asset.collision_vertices.is_empty());
    assert_eq!(asset.meshes.len(), 1);
    assert_eq!(asset.node_meshes, vec![(1, 0)]);
    assert!(asset.node_colliders.is_empty());
    assert!(!asset.meshlets.is_empty());
}

fn sphere_points(count: usize) -> Vec<[f32; 3]> {
    const GOLDEN_ANGLE: f32 = 2.399_963_2;
    (0..count)
        .map(|index| {
            let y = 1.0 - 2.0 * (index as f32 + 0.5) / count as f32;
            let radius = (1.0 - y * y).sqrt();
            let angle = index as f32 * GOLDEN_ANGLE;
            [radius * angle.cos(), y, radius * angle.sin()]
        })
        .collect()
}

#[test]
fn a_non_finite_vertex_drops_its_level() {
    let mut fixture = ContentFixture::new();
    let positions = [
        [0.0, 1.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        [f32::NAN, 0.0, 0.0],
    ];
    let broken = fixture.geometry(vec![content_primitive(&positions, Some(&[0, 1, 2]), None)]);
    let broken_node = fixture.mesh_node("broken", broken);
    let good = triangle_geometry(&mut fixture);
    let good_node = fixture.mesh_node("good", good);
    fixture.roots(&[broken_node, good_node]);

    let asset = packed(fixture.build());

    assert_eq!(asset.node_names, vec!["__ROOT__", "broken", "good"]);
    assert_eq!(asset.meshes.len(), 2);
    assert_eq!(asset.meshes[0].detail_count, 0);
    assert_eq!(asset.details.len(), 1);
    assert!(asset.details[0].lod.is_some());
    assert!(!asset.meshlets.is_empty());
}

#[test]
fn a_collision_hull_with_too_many_faces_is_dropped() {
    let hull = content_primitive(&sphere_points(13_000), None, None);
    let content = collided(
        vec![content_primitive(&TRIANGLE, Some(&[0, 1, 2]), None)],
        vec![hull],
    );

    let asset = packed(content);

    assert_eq!(asset.collision_groups.len(), 1);
    assert_eq!(asset.collision_groups[0].collision_mesh_count, 0);
    assert!(asset.collision_meshes.is_empty());
    assert!(asset.collision_vertices.is_empty());
    assert!(!asset.meshlets.is_empty());
}
