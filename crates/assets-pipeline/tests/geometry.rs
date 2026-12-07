use assets::{
    CollisionMeshAsset, DetailRecord, GeometryAsset, GeometryAssetBuilder, GeometryAssetId,
    GlbImageSelector, GpuPackedStaticVertexAttributes, GpuPackedStaticVertexPosition, ImageAssetId,
    ImageAssetPath, ImageAssetPurpose, MaterialAsset, MaterialRecord, MeshBoundsAsset,
    MeshLodAsset, MeshRecord, MeshletAsset, MeshletAssetBounds, MeshletRecord, ModelRecord,
    NodeAsset, NodeAssetTransform, Threshold, load_asset, oct_decode, oct_encode, save_asset,
};
use assets_pipeline::{
    AssetImportError, AssetPipelineError, Rejection,
    content::{
        ColliderContent, Content, DetailContent, Geometry, GeometryContent, GeometryImporter,
        HullContent, Image, ImageData, Material, MaterialContent, MeshContent, ModelContent, Node,
        NodeContent, Primitive, PrimitiveContent, VertexContent,
    },
    processor::{GeometryImportSettings, GeometryProcessor, LegacyProcessor},
};
use async_pool::Executor;
use bytes::Bytes;
use glam::Vec3;
use gltf::json::{
    self, Accessor, Index, Root,
    accessor::{ComponentType, GenericComponentType, Type, sparse},
    buffer,
    mesh::{Mode, Semantic},
    scene,
    validation::{Checked, USize64},
};
use std::{collections::BTreeMap, num::NonZeroUsize, sync::Arc};
use vfs::{MemorySource, Mount, MountPoint, Vfs, VfsPath};

fn writable_vfs() -> (Vfs, Executor) {
    let source = Arc::new(MemorySource::new());
    let mut builder = Vfs::builder(Executor::new(NonZeroUsize::new(2).unwrap()));
    builder
        .mount(Mount {
            point: MountPoint::new("/").unwrap(),
            source,
            priority: 0,
            writable: true,
        })
        .unwrap();
    (
        builder.build(),
        Executor::new(NonZeroUsize::new(1).unwrap()),
    )
}

fn save(vfs: &Vfs, io: &Executor, path: &str, data: Vec<u8>) -> VfsPath {
    let path = VfsPath::new(path).unwrap();
    io.block_on(vfs.save(&path, Bytes::from(data))).unwrap();
    path
}

fn glb_container(json: &str, bin: &[u8]) -> Vec<u8> {
    let mut json = json.as_bytes().to_vec();
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    let mut bin = bin.to_vec();
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    let has_bin = !bin.is_empty();

    let total = 12 + 8 + json.len() + if has_bin { 8 + bin.len() } else { 0 };
    let mut data = Vec::with_capacity(total);
    data.extend_from_slice(b"glTF");
    data.extend_from_slice(&2u32.to_le_bytes());
    data.extend_from_slice(&(total as u32).to_le_bytes());
    data.extend_from_slice(&(json.len() as u32).to_le_bytes());
    data.extend_from_slice(b"JSON");
    data.extend_from_slice(&json);
    if has_bin {
        data.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        data.extend_from_slice(b"BIN\0");
        data.extend_from_slice(&bin);
    }
    data
}

#[derive(Default)]
struct PrimitiveData<'a> {
    positions: &'a [[f32; 3]],
    normals: Option<&'a [[f32; 3]]>,
    uvs: Option<&'a [[f32; 2]]>,
    second_uvs: Option<&'a [[f32; 2]]>,
    indices: Option<&'a [u32]>,
    mode: Option<Mode>,
    material: Option<Index<json::Material>>,
    morph: bool,
}

struct Fixture {
    root: Root,
    bin: Vec<u8>,
    external: Option<String>,
}

impl Fixture {
    fn new() -> Self {
        let mut root = Root::default();
        root.asset.version = String::from("2.0");
        Self {
            root,
            bin: Vec::new(),
            external: None,
        }
    }

    fn view(&mut self, data: &[u8]) -> Index<buffer::View> {
        let offset = self.bin.len();
        self.bin.extend_from_slice(data);
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        self.root.push(buffer::View {
            buffer: Index::new(0),
            byte_length: USize64::from(data.len()),
            byte_offset: Some(USize64::from(offset)),
            byte_stride: None,
            name: None,
            target: None,
            extensions: None,
            extras: Default::default(),
        })
    }

    fn accessor(
        &mut self,
        data: &[u8],
        count: usize,
        type_: Type,
        bounds: Option<(json::Value, json::Value)>,
    ) -> Index<Accessor> {
        let view = self.view(data);
        self.push_accessor(Some(view), count, type_, bounds, None)
    }

    fn push_accessor(
        &mut self,
        buffer_view: Option<Index<buffer::View>>,
        count: usize,
        type_: Type,
        bounds: Option<(json::Value, json::Value)>,
        sparse: Option<sparse::Sparse>,
    ) -> Index<Accessor> {
        let (min, max) = bounds.unzip();
        self.root.push(Accessor {
            buffer_view,
            byte_offset: None,
            count: USize64::from(count),
            component_type: Checked::Valid(GenericComponentType(ComponentType::F32)),
            extensions: None,
            extras: Default::default(),
            type_: Checked::Valid(type_),
            min,
            max,
            name: None,
            normalized: false,
            sparse,
        })
    }

    fn vec3(&mut self, values: &[[f32; 3]]) -> Index<Accessor> {
        let data = floats(values.iter().flat_map(|value| value.iter().copied()));
        let bounds = bounds(values.iter().copied());
        self.accessor(&data, values.len(), Type::Vec3, bounds)
    }

    fn vec2(&mut self, values: &[[f32; 2]]) -> Index<Accessor> {
        let data = floats(values.iter().flat_map(|value| value.iter().copied()));
        self.accessor(&data, values.len(), Type::Vec2, None)
    }

    fn indices(&mut self, values: &[u32]) -> Index<Accessor> {
        let mut data = Vec::with_capacity(values.len() * 4);
        for value in values {
            data.extend_from_slice(&value.to_le_bytes());
        }
        let view = self.view(&data);
        self.root.push(Accessor {
            buffer_view: Some(view),
            byte_offset: None,
            count: USize64::from(values.len()),
            component_type: Checked::Valid(GenericComponentType(ComponentType::U32)),
            extensions: None,
            extras: Default::default(),
            type_: Checked::Valid(Type::Scalar),
            min: None,
            max: None,
            name: None,
            normalized: false,
            sparse: None,
        })
    }

    fn primitive(&mut self, data: PrimitiveData<'_>) -> json::mesh::Primitive {
        let mut attributes = BTreeMap::new();
        attributes.insert(
            Checked::Valid(Semantic::Positions),
            self.vec3(data.positions),
        );
        if let Some(normals) = data.normals {
            attributes.insert(Checked::Valid(Semantic::Normals), self.vec3(normals));
        }
        if let Some(uvs) = data.uvs {
            attributes.insert(Checked::Valid(Semantic::TexCoords(0)), self.vec2(uvs));
        }
        if let Some(uvs) = data.second_uvs {
            attributes.insert(Checked::Valid(Semantic::TexCoords(1)), self.vec2(uvs));
        }
        json::mesh::Primitive {
            attributes,
            extensions: None,
            extras: Default::default(),
            indices: data.indices.map(|indices| self.indices(indices)),
            material: data.material,
            mode: data
                .mode
                .map_or(Checked::Valid(Mode::Triangles), Checked::Valid),
            targets: data.morph.then(|| {
                vec![json::mesh::MorphTarget {
                    positions: Some(self.vec3(data.positions)),
                    normals: None,
                    tangents: None,
                }]
            }),
        }
    }

    fn mesh(
        &mut self,
        name: &str,
        primitives: Vec<json::mesh::Primitive>,
    ) -> Index<json::mesh::Mesh> {
        self.root.push(json::mesh::Mesh {
            extensions: None,
            extras: Default::default(),
            name: Some(name.to_owned()),
            primitives,
            weights: None,
        })
    }

    fn node(&mut self, name: &str) -> Index<scene::Node> {
        self.root.push(scene::Node {
            name: Some(name.to_owned()),
            ..Default::default()
        })
    }

    fn mesh_node(&mut self, name: &str, mesh: Index<json::mesh::Mesh>) -> Index<scene::Node> {
        self.root.push(scene::Node {
            name: Some(name.to_owned()),
            mesh: Some(mesh),
            ..Default::default()
        })
    }

    fn children(&mut self, parent: Index<scene::Node>, children: &[Index<scene::Node>]) {
        self.root.nodes[parent.value()].children = Some(children.to_vec());
    }

    fn scene(&mut self, roots: &[Index<scene::Node>]) {
        let scene = self.root.push(scene::Scene {
            extensions: None,
            extras: Default::default(),
            name: None,
            nodes: roots.to_vec(),
        });
        self.root.scene = Some(scene);
    }

    fn glb(mut self) -> Vec<u8> {
        if !self.bin.is_empty() {
            let byte_length = USize64::from(self.bin.len());
            let uri = self.external.clone();
            self.root.buffers.push(json::Buffer {
                byte_length,
                name: None,
                uri,
                extensions: None,
                extras: Default::default(),
            });
        }
        let json = json::serialize::to_string(&self.root).unwrap();
        glb_container(&json, &self.bin)
    }
}

const TRIANGLE: [[f32; 3]; 3] = [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
const NORMALS: [[f32; 3]; 3] = [[0.0, 1.0, 0.0], [0.0, 1.0, 0.0], [0.0, 1.0, 0.0]];
const UVS: [[f32; 2]; 3] = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];

fn floats(values: impl Iterator<Item = f32>) -> Vec<u8> {
    let values = values.collect::<Vec<_>>();
    let mut data = Vec::with_capacity(values.len() * 4);
    for value in values {
        data.extend_from_slice(&value.to_le_bytes());
    }
    data
}

fn bounds(values: impl Iterator<Item = [f32; 3]>) -> Option<(json::Value, json::Value)> {
    let mut minimum = [f32::INFINITY; 3];
    let mut maximum = [f32::NEG_INFINITY; 3];
    let mut any = false;
    for value in values {
        any = true;
        for axis in 0..3 {
            minimum[axis] = minimum[axis].min(value[axis]);
            maximum[axis] = maximum[axis].max(value[axis]);
        }
    }
    any.then(|| {
        (
            gltf::json::serialize::to_value(minimum).unwrap(),
            gltf::json::serialize::to_value(maximum).unwrap(),
        )
    })
}

fn import_content(
    vfs: &Vfs,
    io: &Executor,
    path: &VfsPath,
) -> Result<GeometryContent, AssetImportError> {
    io.block_on(GeometryImporter::new(vfs).import(path))
}

fn try_import(
    vfs: &Vfs,
    io: &Executor,
    path: &VfsPath,
    settings: &GeometryImportSettings,
) -> Result<GeometryAsset, AssetImportError> {
    let content = import_content(vfs, io, path)?;
    Ok(LegacyProcessor::new(settings.clone())
        .process(content)
        .expect("the imported content is processable"))
}

fn import(
    vfs: &Vfs,
    io: &Executor,
    path: &VfsPath,
    settings: &GeometryImportSettings,
) -> GeometryAsset {
    try_import(vfs, io, path, settings).unwrap()
}

fn round_trip(
    vfs: &Vfs,
    io: &Executor,
    path: &VfsPath,
    settings: &GeometryImportSettings,
    asset: GeometryAsset,
) -> GeometryAsset {
    let id = GeometryAssetId::new(path.clone(), settings.fingerprint());
    io.block_on(save_asset(vfs, id.clone(), asset)).unwrap();
    io.block_on(load_asset(vfs, id)).unwrap()
}

fn import_and_load(
    vfs: &Vfs,
    io: &Executor,
    path: &VfsPath,
    settings: &GeometryImportSettings,
) -> GeometryAsset {
    let asset = import(vfs, io, path, settings);
    round_trip(vfs, io, path, settings, asset)
}

fn stored_payload(vfs: &Vfs, io: &Executor) -> Vec<u8> {
    let cache = VfsPath::new("/cache").unwrap();
    let entries = io.block_on(vfs.read_dir(&cache)).unwrap();
    assert_eq!(entries.len(), 1, "exactly one payload is stored");
    let path = VfsPath::new(format!("/cache/{}", entries[0].name)).unwrap();
    io.block_on(vfs.load(&path)).unwrap().to_vec()
}

fn stripped_triangles(asset: &GeometryAsset) -> Vec<[[f32; 3]; 3]> {
    (0..asset.details.len())
        .filter(|detail| asset.details[*detail].lod.is_some())
        .flat_map(|detail| detail_triangles(asset, detail))
        .collect()
}

fn z_up(vector: [f32; 3]) -> [f32; 3] {
    [vector[0], -vector[2], vector[1]]
}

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

fn map_id(path: &VfsPath, image: usize, purpose: ImageAssetPurpose) -> ImageAssetId {
    ImageAssetId::new(
        ImageAssetPath::Glb {
            glb: path.clone(),
            image: GlbImageSelector::Index(image),
        },
        purpose,
    )
    .with_mips(true)
}

fn default_material() -> MaterialContent {
    MaterialContent {
        name: String::new(),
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

fn triangle_scene(fixture: &mut Fixture, data: PrimitiveData<'_>) -> Index<scene::Node> {
    let primitive = fixture.primitive(data);
    let mesh = fixture.mesh("triangle", vec![primitive]);
    let node = fixture.mesh_node("triangle", mesh);
    fixture.scene(&[node]);
    node
}

const QUAD_NORMALS: [[f32; 3]; 6] = [[0.0, 1.0, 0.0]; 6];
const QUAD_UVS: [[f32; 2]; 6] = [
    [0.0, 0.0],
    [1.0, 0.0],
    [0.0, 1.0],
    [1.0, 0.0],
    [1.0, 1.0],
    [0.0, 1.0],
];

fn triangle_quad() -> Vec<u8> {
    let mut fixture = Fixture::new();
    let primitive = fixture.primitive(PrimitiveData {
        positions: &PLANE_QUAD,
        normals: Some(&QUAD_NORMALS),
        uvs: Some(&QUAD_UVS),
        indices: Some(&PLANE_QUAD_INDICES),
        ..Default::default()
    });
    let mesh = fixture.mesh("quad", vec![primitive]);
    let node = fixture.mesh_node("quad", mesh);
    fixture.scene(&[node]);
    fixture.glb()
}

fn detail_chain() -> Vec<u8> {
    let mut fixture = Fixture::new();
    let high = fixture.primitive(PrimitiveData {
        positions: &TRIANGLE,
        normals: Some(&NORMALS),
        indices: Some(&[0, 1, 2]),
        ..Default::default()
    });
    let high = fixture.mesh("detail", vec![high]);
    let low = fixture.primitive(PrimitiveData {
        positions: &LARGE,
        normals: Some(&NORMALS),
        indices: Some(&[0, 1, 2]),
        ..Default::default()
    });
    let low = fixture.mesh("detail-low", vec![low]);
    let high = fixture.mesh_node("detail-50", high);
    let low = fixture.mesh_node("detail", low);
    let group = fixture.node("group");
    fixture.children(group, &[high, low]);
    fixture.scene(&[group]);
    fixture.glb()
}

fn ranged_scene() -> Vec<u8> {
    let mut fixture = Fixture::new();
    let high = fixture.primitive(PrimitiveData {
        positions: &TRIANGLE,
        normals: Some(&NORMALS),
        indices: Some(&[0, 1, 2]),
        ..Default::default()
    });
    let high = fixture.mesh("wall", vec![high]);
    let low = fixture.primitive(PrimitiveData {
        positions: &PLANE_QUAD,
        normals: Some(&QUAD_NORMALS),
        uvs: Some(&QUAD_UVS),
        indices: Some(&PLANE_QUAD_INDICES),
        ..Default::default()
    });
    let low = fixture.mesh("wall-low", vec![low]);
    let floor = fixture.primitive(PrimitiveData {
        positions: &TRIANGLE,
        normals: Some(&NORMALS),
        indices: Some(&[0, 1, 2]),
        ..Default::default()
    });
    let floor = fixture.mesh("floor", vec![floor]);
    let hull = fixture.primitive(PrimitiveData {
        positions: &CUBE,
        indices: Some(&CUBE_INDICES),
        ..Default::default()
    });
    let hull = fixture.mesh("COL-wall", vec![hull]);
    let wall_high = fixture.mesh_node("wall-50", high);
    let wall_low = fixture.mesh_node("wall", low);
    let floor = fixture.mesh_node("floor", floor);
    let hull = fixture.mesh_node("COL-wall", hull);
    let a = fixture.node("A");
    fixture.children(a, &[wall_high, wall_low, floor, hull]);
    let b = fixture.node("B");
    let shared = fixture.mesh_node("wall", high);
    fixture.children(b, &[shared]);
    fixture.scene(&[a, b]);
    fixture.glb()
}

fn uv_primitive(positions: &[[f32; 3]], uvs: &[[f32; 2]], indices: &[u32]) -> PrimitiveContent {
    PrimitiveContent {
        material: 0,
        vertices: positions
            .iter()
            .zip(uvs)
            .map(|(position, uv)| VertexContent {
                position: *position,
                normal: [0.0, 1.0, 0.0],
                uv: *uv,
            })
            .collect(),
        indices: indices.to_vec(),
    }
}

fn stored_vertices(asset: &GeometryAsset, detail: usize) -> Vec<([f32; 3], [f32; 2])> {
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

fn first_detail(
    content: &GeometryContent,
    model: usize,
) -> &[assets_pipeline::content::PrimitiveContent] {
    content.models[model].meshes[0].details[0]
        .primitives
        .as_ref()
        .unwrap()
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

fn source_primitive(positions: &[[f32; 3]], indices: &[u32], material: u32) -> PrimitiveContent {
    PrimitiveContent {
        material,
        vertices: positions
            .iter()
            .map(|position| VertexContent {
                position: *position,
                normal: [0.0, 1.0, 0.0],
                uv: [position[0], position[2]],
            })
            .collect(),
        indices: indices.to_vec(),
    }
}

fn single_mesh_content(
    name: &str,
    details: Vec<(u8, Vec<PrimitiveContent>)>,
    materials: Vec<MaterialContent>,
) -> GeometryContent {
    GeometryContent {
        models: vec![ModelContent {
            name: name.to_owned(),
            roots: vec![0],
            nodes: vec![NodeContent {
                name: name.to_owned(),
                transform: NodeAssetTransform {
                    translate: [0.0, 0.0, 0.0],
                    rotate: [0.0, 0.0, 0.0, 1.0],
                    scale: [1.0, 1.0, 1.0],
                },
                children: Vec::new(),
            }],
            node_meshes: vec![(0, 0)],
            node_colliders: Vec::new(),
            meshes: vec![MeshContent {
                name: name.to_owned(),
                details: details
                    .into_iter()
                    .map(|(threshold, primitives)| DetailContent {
                        threshold: Threshold::new(threshold)
                            .expect("the fixture threshold is in range"),
                        primitives: Some(primitives),
                    })
                    .collect(),
            }],
            colliders: Vec::new(),
        }],
        materials,
    }
}

fn one_detail_content(
    primitives: Vec<PrimitiveContent>,
    materials: Vec<MaterialContent>,
) -> GeometryContent {
    single_mesh_content("mesh", vec![(0, primitives)], materials)
}

fn one_detail(positions: &[[f32; 3]], indices: &[u32], material: u32) -> GeometryContent {
    one_detail_content(
        vec![source_primitive(positions, indices, material)],
        vec![default_material()],
    )
}

#[test]
fn detail_thresholds_are_descending() {
    let mut fixture = ContentFixture::new();
    let geometry = triangle_geometry(&mut fixture);
    let low = fixture.mesh_node("a", geometry);
    let high = fixture.mesh_node("a-50", geometry);
    let group = fixture.node("group");
    fixture.children(group, &[low, high]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    assert_eq!(
        asset
            .details
            .iter()
            .map(|detail| detail.threshold)
            .collect::<Vec<_>>(),
        vec![50, 0]
    );
    assert!(asset.details.iter().all(|detail| detail.lod.is_some()));
    assert_eq!(asset.meshes.len(), 1);
    assert_eq!(asset.meshes[0].first_detail, 0);
    assert_eq!(asset.meshes[0].detail_count, 2);
    assert_eq!(asset.models[0].node_names, vec!["group", "a"]);
    assert_eq!(asset.models[0].node_meshes, vec![(1, 0)]);
}

#[test]
fn a_name_without_a_detail_suffix_has_threshold_zero() {
    let mut fixture = ContentFixture::new();
    let geometry = triangle_geometry(&mut fixture);
    let node = fixture.mesh_node("wall", geometry);
    fixture.roots(&[node]);

    let asset = packed(fixture.build());

    assert_eq!(asset.models[0].node_names, vec!["wall"]);
    assert_eq!(asset.details.len(), 1);
    assert_eq!(asset.details[0].threshold, 0);
    assert!(asset.details[0].lod.is_some());
}

#[test]
fn a_suffix_outside_the_threshold_range_is_a_normal_name() {
    let mut fixture = ContentFixture::new();
    let geometry = triangle_geometry(&mut fixture);
    let node = fixture.mesh_node("wall-101", geometry);
    fixture.roots(&[node]);

    let asset = packed(fixture.build());

    assert_eq!(asset.models[0].node_names, vec!["wall-101"]);
    assert_eq!(asset.details.len(), 1);
    assert_eq!(asset.details[0].threshold, 0);
    assert!(asset.details[0].lod.is_some());
}

#[test]
fn a_level_without_triangles_is_allowed_only_last() {
    let mut accepted = ContentFixture::new();
    let full = accepted.geometry(vec![content_primitive(&TRIANGLE, Some(&[0, 1, 2]), None)]);
    let empty = accepted.geometry(vec![content_primitive(&TRIANGLE, Some(&[]), None)]);
    let high = accepted.mesh_node("mesh-50", full);
    let low = accepted.mesh_node("mesh", empty);
    let group = accepted.node("group");
    accepted.children(group, &[high, low]);
    accepted.roots(&[group]);

    let asset = packed(accepted.build());

    assert!(asset.details[0].lod.is_some());
    assert!(asset.details[1].lod.is_none());
    assert_eq!(asset.details[1].threshold, 0);

    let mut rejected = ContentFixture::new();
    let full = rejected.geometry(vec![content_primitive(&TRIANGLE, Some(&[0, 1, 2]), None)]);
    let empty = rejected.geometry(vec![content_primitive(&TRIANGLE, Some(&[]), None)]);
    let high = rejected.mesh_node("mesh-50", empty);
    let low = rejected.mesh_node("mesh", full);
    let group = rejected.node("group");
    rejected.children(group, &[high, low]);
    rejected.roots(&[group]);

    assert_eq!(
        process_content(rejected.build()).unwrap_err(),
        Rejection::EmptyDetailLevel {
            mesh: String::from("mesh"),
            threshold: 50,
        }
    );
}

#[test]
fn two_equal_chains_share_one_mesh() {
    let mut fixture = ContentFixture::new();
    let geometry = triangle_geometry(&mut fixture);
    let first = fixture.mesh_node("wall", geometry);
    let copy = fixture.mesh_node("wall_copy", geometry);
    let group = fixture.node("group");
    fixture.children(group, &[first, copy]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    assert_eq!(asset.meshes.len(), 1);
    assert_eq!(
        asset.models[0].node_names,
        vec!["group", "wall", "wall_copy"]
    );
    assert_eq!(asset.models[0].node_meshes, vec![(1, 0), (2, 0)]);
}

#[test]
fn material_fields_round_trip() {
    let mut fixture = ContentFixture::new();
    let image = fixture.image("albedo", ImageData::Embedded(vec![1, 2, 3]));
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
    assert_eq!(
        painted.base_color_map,
        Some(map_id(&content_source(), 0, ImageAssetPurpose::Texture))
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
fn a_missing_image_keeps_the_identifier() {
    let mut fixture = ContentFixture::new();
    let path = VfsPath::new("/models/missing.png").unwrap();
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
    assert_eq!(
        asset.materials[0].base_color_map,
        Some(
            ImageAssetId::new(ImageAssetPath::File(path), ImageAssetPurpose::Texture)
                .with_mips(true)
        )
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
fn a_collision_object_keeps_its_own_transform() {
    let mut nested = ContentFixture::new();
    let visual = triangle_geometry(&mut nested);
    let hull = nested.geometry(vec![cube_hull_primitive()]);
    let wall = nested.mesh_node("wall", visual);
    let collision = nested.mesh_node("COL-wall", hull);
    nested.children(wall, &[collision]);
    let group = nested.node("group");
    nested.translate(group, [0.0, 0.0, 2.0]);
    nested.children(group, &[wall]);
    nested.roots(&[group]);

    let asset = packed(nested.build());

    assert_eq!(asset.collision_groups.len(), 1);
    assert_eq!(asset.collision_groups[0].collision_mesh_count, 1);
    assert_eq!(asset.models[0].node_colliders, vec![(2, 0)]);
    assert_eq!(asset.models[0].nodes[1].first_child, 2);

    let mut moved = ContentFixture::new();
    let visual = triangle_geometry(&mut moved);
    let hull = moved.geometry(vec![cube_hull_primitive()]);
    let wall = moved.mesh_node("wall", visual);
    let collision = moved.mesh_node("COL-wall", hull);
    moved.translate(collision, [0.0, 0.0, 1.0]);
    let group = moved.node("group");
    moved.translate(group, [0.0, 0.0, 2.0]);
    moved.children(group, &[wall, collision]);
    moved.roots(&[group]);

    let asset = packed(moved.build());

    assert_eq!(asset.models[0].node_colliders, vec![(2, 0)]);
    assert_eq!(
        asset.models[0].transformations[2].translate,
        [0.0, 0.0, 1.0]
    );
}

#[test]
fn a_collision_belongs_to_a_node_and_not_a_detail_level() {
    let mut fixture = ContentFixture::new();
    let visual = triangle_geometry(&mut fixture);
    let low = fixture.mesh_node("wall", visual);
    let high = fixture.mesh_node("wall-50", visual);
    let hull = fixture.geometry(vec![cube_hull_primitive()]);
    let collision = fixture.mesh_node("COL-wall", hull);
    let group = fixture.node("group");
    fixture.children(group, &[low, high, collision]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    assert_eq!(asset.meshes.len(), 1);
    assert_eq!(asset.details.len(), 2);
    assert_eq!(asset.models[0].node_meshes, vec![(1, 0)]);
    assert_eq!(asset.models[0].node_colliders, vec![(2, 0)]);
    assert_eq!(asset.collision_groups.len(), 1);
    assert_eq!(asset.collision_meshes.len(), 1);
}

fn second_material() -> MaterialContent {
    MaterialContent {
        name: String::from("second"),
        base_color: [0.5; 4],
        ..default_material()
    }
}

fn processed(content: GeometryContent) -> GeometryAsset {
    LegacyProcessor::new(GeometryImportSettings::default())
        .process(content)
        .unwrap()
}

fn detail_lod(asset: &GeometryAsset, detail: usize) -> MeshLodAsset {
    asset.details[detail]
        .lod
        .expect("the detail level has geometry")
}

fn meshlets_of(asset: &GeometryAsset, detail: usize) -> &[MeshletAsset] {
    let lod = detail_lod(asset, detail);
    let first = lod.first_meshlet as usize;
    &asset.meshlets[first..first + lod.meshlet_count as usize]
}

fn strip_of(asset: &GeometryAsset, meshlet: MeshletAsset) -> &[u8] {
    let first = meshlet.first_index as usize;
    &asset.indices[first..first + meshlet.triangle_count as usize + 2]
}

fn window_of(asset: &GeometryAsset, meshlet: MeshletAsset) -> usize {
    strip_of(asset, meshlet)
        .iter()
        .copied()
        .max()
        .map_or(0, |largest| largest as usize + 1)
}

fn stored_position(asset: &GeometryAsset, lod: MeshLodAsset, index: usize) -> [f32; 3] {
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

fn detail_triangles(asset: &GeometryAsset, detail: usize) -> Vec<[[f32; 3]; 3]> {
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

fn source_triangle_keys(primitives: &[PrimitiveContent]) -> Vec<[[i32; 3]; 3]> {
    let mut triangles = Vec::new();
    for primitive in primitives {
        for triangle in primitive.indices.as_chunks::<3>().0 {
            triangles.push(triangle.map(|index| primitive.vertices[index as usize].position));
        }
    }
    triangle_keys(triangles)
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
    let primitive = source_primitive(&PLANE_QUAD, &PLANE_QUAD_INDICES, 0);
    let expected = source_triangle_keys(std::slice::from_ref(&primitive));
    let asset = processed(one_detail_content(
        vec![primitive],
        vec![default_material()],
    ));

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

    let (vfs, io) = writable_vfs();
    let path = save(&vfs, &io, "/models/quad.glb", triangle_quad());
    let asset = import_and_load(&vfs, &io, &path, &GeometryImportSettings::default());
    let source = PrimitiveContent {
        material: 0,
        vertices: PLANE_QUAD
            .map(|position| VertexContent {
                position: z_up(position),
                normal: [0.0, 1.0, 0.0],
                uv: [0.0, 0.0],
            })
            .to_vec(),
        indices: PLANE_QUAD_INDICES.to_vec(),
    };
    let expected = source_triangle_keys(std::slice::from_ref(&source));

    assert_eq!(triangle_keys(stripped_triangles(&asset)), expected);

    let windows = meshlets_of(&asset, 0)
        .iter()
        .map(|meshlet| window_of(&asset, *meshlet))
        .sum::<usize>();
    assert_eq!(asset.positions.len(), windows);
    assert_eq!(asset.attributes.len(), asset.positions.len());
    assert!(asset.collision_vertices.is_empty());
    assert!(asset.collision_indices.is_empty());
}

#[test]
fn imported_strips_reconstruct_the_source_triangles() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    triangle_scene(
        &mut fixture,
        PrimitiveData {
            positions: &TRIANGLE,
            normals: Some(&NORMALS),
            uvs: Some(&UVS),
            indices: Some(&[0, 1, 2]),
            ..Default::default()
        },
    );
    let path = save(&vfs, &io, "/models/strips.glb", fixture.glb());
    let content = import_content(&vfs, &io, &path).unwrap();
    let expected = source_triangle_keys(first_detail(&content, 0));
    let asset = processed(content);

    assert_eq!(detail_lod(&asset, 0).meshlet_count, 1);
    assert_eq!(triangle_keys(detail_triangles(&asset, 0)), expected);
    assert!(asset.collision_indices.is_empty());
    assert!(asset.collision_vertices.is_empty());
}

#[test]
fn strip_layout() {
    let asset = processed(one_detail(&PLANE_QUAD, &PLANE_QUAD_INDICES, 0));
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
    let asset = processed(one_detail(&positions, &indices, 0));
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
    let quad = source_primitive(&PLANE_QUAD, &PLANE_QUAD_INDICES, 1);
    let triangle = source_primitive(&TRIANGLE, &[0, 1, 2], 0);
    let asset = processed(one_detail_content(
        vec![quad, triangle],
        vec![default_material(), second_material()],
    ));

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
    let primitive = source_primitive(&positions, &indices, 0);
    let expected = source_triangle_keys(std::slice::from_ref(&primitive));
    let asset = processed(one_detail_content(
        vec![primitive],
        vec![default_material()],
    ));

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
    let primitive = source_primitive(&positions, &indices, 0);
    let expected = source_triangle_keys(std::slice::from_ref(&primitive));
    let asset = processed(one_detail_content(
        vec![primitive],
        vec![default_material()],
    ));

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
    let asset = processed(one_detail(&positions, &indices, 0));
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

fn face_normals(asset: &GeometryAsset, lod: MeshLodAsset, meshlet: MeshletAsset) -> Vec<[f32; 3]> {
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

fn decoded_sphere(
    asset: &GeometryAsset,
    mesh: usize,
    bounds: MeshletAssetBounds,
) -> ([f32; 3], f32) {
    let decoded = bounds.decode(asset.bounds[mesh]);
    (decoded.center, decoded.radius)
}

fn decoded_cone(
    asset: &GeometryAsset,
    mesh: usize,
    bounds: MeshletAssetBounds,
) -> ([f32; 3], [f32; 3], f32) {
    let decoded = bounds.decode(asset.bounds[mesh]);
    (decoded.cone_apex, decoded.cone_axis, decoded.cone_cutoff)
}

#[test]
fn a_primitive_without_a_surface_leaves_an_empty_level() {
    let asset = processed(one_detail(&[[2.0, 0.0, 0.0]; 3], &[0, 1, 2], 0));
    assert!(asset.details[0].lod.is_none());
    assert!(asset.meshlets.is_empty());

    let content = one_detail_content(
        vec![
            source_primitive(&[[2.0, 0.0, 0.0]; 3], &[0, 1, 2], 0),
            source_primitive(&PLANE_QUAD, &PLANE_QUAD_INDICES, 0),
        ],
        vec![default_material()],
    );
    let asset = processed(content);
    assert!(asset.details[0].lod.is_some());
    assert!(!asset.meshlets.is_empty());
}

#[test]
fn meshlet_bounds() {
    let asset = processed(one_detail(&PLANE_QUAD, &PLANE_QUAD_INDICES, 0));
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
    let asset = processed(one_detail(&OPPOSITE, &PLANE_QUAD_INDICES, 0));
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
    let asset = processed(one_detail(&positions, &indices, 0));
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
        assert!(
            (cutoff - (1.0 - mindp * mindp).max(0.0).sqrt()).abs() < 1e-2,
            "the cutoff is not the cosine of the cone half-angle"
        );
    }
}

const CONNECTOR_VERTICES: [[f32; 3]; 4] = [
    [0.0, 0.0, 0.0],
    [0.1, 0.0, 0.0],
    [0.0, 0.0, 0.1],
    [0.5, 0.0, 0.5],
];

fn connector_bounds(radius: u16) -> MeshletAssetBounds {
    MeshletAssetBounds {
        center: [0; 3],
        radius,
        cone_apex: [0; 3],
        cone_axis: oct_encode([0.0, 1.0, 0.0]),
        cone_cutoff: 32767,
    }
}

fn connector_asset(bounds: MeshletAssetBounds) -> GeometryAsset {
    let positions = CONNECTOR_VERTICES
        .map(|position| {
            GpuPackedStaticVertexPosition::new(
                position.map(|component| (component * 32767.0).round() as i16),
            )
        })
        .to_vec();
    let attributes = CONNECTOR_VERTICES
        .map(|_| {
            GpuPackedStaticVertexAttributes::new(
                oct_encode([0.0, 1.0, 0.0]),
                oct_encode([1.0, 0.0, 0.0]),
                1,
                [0; 2],
            )
        })
        .to_vec();
    let nodes = [NodeAsset {
        next_sibling: NodeAsset::NONE,
        first_child: NodeAsset::NONE,
    }];
    let transformations = [NodeAssetTransform {
        translate: [0.0; 3],
        rotate: [0.0, 0.0, 0.0, 1.0],
        scale: [1.0; 3],
    }];
    let node_names = [String::from("connector")];
    let node_meshes = [(0, 0)];

    let mut builder = GeometryAssetBuilder::new();
    builder.push_material(MaterialRecord {
        name: String::from("connector"),
        material: MaterialAsset {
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
        },
    });
    let mut model = builder.push_model(ModelRecord {
        name: "connector",
        roots: &[0],
        nodes: &nodes,
        transformations: &transformations,
        node_names: &node_names,
        node_meshes: &node_meshes,
        node_colliders: &[],
    });
    let mut mesh = model.push_mesh(MeshRecord {
        name: "connector",
        bounds: MeshBoundsAsset {
            center: [0.0; 3],
            radius: 1.0,
        },
    });
    let mut detail = mesh.push_detail(DetailRecord {
        threshold: Threshold::ZERO,
    });
    let mut lod = detail.push_lod(1.0, 1.0);
    lod.push_meshlet(MeshletRecord {
        material_index: 0,
        bounds,
        positions: &positions,
        attributes: &attributes,
        strip: &[0, 1, 2, 2, 3, 2],
    });
    drop(lod);
    drop(mesh);
    drop(model);
    builder.finish()
}

#[test]
#[should_panic(expected = "outside the bounds sphere")]
fn a_meshlet_sphere_must_cover_a_connector_only_vertex() {
    let window = connector_bounds(32769);
    let asset = connector_asset(window);
    let (center, radius) = decoded_sphere(&asset, 0, window);
    for vertex in CONNECTOR_VERTICES {
        assert!(distance(center, vertex) <= radius, "{vertex:?} is outside");
    }

    let tight = connector_bounds(6557);
    let (center, radius) = decoded_sphere(&asset, 0, tight);
    assert!(distance(center, CONNECTOR_VERTICES[3]) > radius);
    let _ = connector_asset(tight);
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
    let asset = processed(one_detail(&SPREAD, &[0, 1, 2], 0));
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
    let asset = processed(one_detail_content(
        vec![uv_primitive(&FLAT_TRIANGLE, &UV_SPREAD, &[0, 1, 2])],
        vec![default_material()],
    ));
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

fn tangent_signs(asset: &GeometryAsset) -> Vec<i8> {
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
    let triangle = uv_primitive(&TANGENT_POSITIONS, &UVS, &[0, 1, 2]);
    let mirrored = uv_primitive(&TANGENT_POSITIONS, &MIRRORED_UVS, &[0, 1, 2]);
    let asset = processed(one_detail_content(vec![triangle], vec![default_material()]));
    let flipped = processed(one_detail_content(vec![mirrored], vec![default_material()]));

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
    let asset = processed(single_mesh_content(
        "scaled",
        vec![
            (100, vec![source_primitive(&TINY, &[0, 1, 2], 0)]),
            (
                50,
                vec![
                    source_primitive(&TRIANGLE, &[0, 1, 2], 0),
                    source_primitive(&SPREAD, &[0, 1, 2], 0),
                ],
            ),
            (0, vec![source_primitive(&LARGE, &[0, 1, 2], 0)]),
        ],
        vec![default_material()],
    ));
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

fn hull(vertices: &[[f32; 3]], indices: &[u32]) -> HullContent {
    HullContent {
        vertices: vertices.to_vec(),
        indices: indices.to_vec(),
    }
}

fn collided(mut content: GeometryContent, hulls: Vec<HullContent>) -> GeometryContent {
    let model = &mut content.models[0];
    let node = u32::try_from(model.nodes.len()).expect("a node count fits in u32");
    let root = model.roots[0] as usize;
    model.nodes.push(NodeContent {
        name: String::from("COL-collider"),
        transform: model.nodes[root].transform,
        children: Vec::new(),
    });
    model.nodes[root].children.push(node);
    let collider = u32::try_from(model.colliders.len()).expect("a collider count fits in u32");
    model.colliders.push(ColliderContent { hulls });
    model.node_colliders.push((node, collider));
    content
}

fn hull_indices(asset: &GeometryAsset, collision: CollisionMeshAsset) -> &[u16] {
    let first = collision.first_collision_index as usize;
    &asset.collision_indices[first..first + collision.collision_triangles as usize * 3]
}

fn hull_positions(asset: &GeometryAsset, collision: CollisionMeshAsset) -> Vec<[f32; 3]> {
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

fn hull_window(asset: &GeometryAsset, collision: CollisionMeshAsset) -> usize {
    hull_indices(asset, collision)
        .iter()
        .map(|index| usize::from(*index) + 1)
        .max()
        .unwrap_or(0)
}

fn hull_volume(asset: &GeometryAsset, collision: CollisionMeshAsset) -> f32 {
    let first = collision.first_collision_vertex as usize;
    let mut total = 0.0f32;
    for triangle in hull_indices(asset, collision).as_chunks::<3>().0 {
        let [a, b, c] =
            triangle.map(|index| asset.collision_vertices[first + usize::from(index)].position);
        total += dot(a, cross(b, c));
    }
    total / 6.0
}

fn geometry_error(content: GeometryContent) -> Rejection {
    match LegacyProcessor::new(GeometryImportSettings::default()).process(content) {
        Err(AssetPipelineError::Geometry(rejection)) => rejection,
        Err(other) => panic!("processing failed with {other:?}"),
        Ok(_) => panic!("the content processed without a geometry error"),
    }
}

#[test]
fn concave_collision_becomes_convex() {
    let asset = processed(collided(
        one_detail(&PLANE_QUAD, &PLANE_QUAD_INDICES, 0),
        vec![hull(&DENTED_CUBE, &DENTED_CUBE_INDICES)],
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
        one_detail(&PLANE_QUAD, &PLANE_QUAD_INDICES, 0),
        vec![hull(&FLAT_TRIANGLE, &[0, 1, 2])],
    );
    let rejection = geometry_error(flat);
    assert_eq!(rejection, Rejection::HullTooFewVertices);

    let coplanar = collided(
        one_detail(&PLANE_QUAD, &PLANE_QUAD_INDICES, 0),
        vec![hull(&COPLANAR_QUAD, &[0, 1, 2, 0, 2, 3])],
    );
    let rejection = geometry_error(coplanar);
    assert_eq!(rejection, Rejection::HullTooFewVertices);
}

#[test]
fn hull_layout() {
    let mut far = CUBE;
    for vertex in &mut far {
        vertex[0] += 10.0;
    }
    let asset = processed(collided(
        one_detail(&PLANE_QUAD, &PLANE_QUAD_INDICES, 0),
        vec![hull(&CUBE, &CUBE_INDICES), hull(&far, &CUBE_INDICES)],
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
    let content = single_mesh_content(
        "wall",
        vec![
            (50, vec![source_primitive(&TRIANGLE, &[0, 1, 2], 0)]),
            (
                0,
                vec![source_primitive(&PLANE_QUAD, &PLANE_QUAD_INDICES, 0)],
            ),
        ],
        vec![default_material()],
    );
    let asset = processed(collided(content, vec![hull(&CUBE, &CUBE_INDICES)]));

    assert_eq!(asset.meshes.len(), 1);
    let mesh = asset.meshes[0];
    assert_eq!(mesh.first_detail, 0);
    assert_eq!(mesh.detail_count, 2);
    assert_eq!(asset.models[0].node_colliders, vec![(1, 0)]);
    assert_eq!(asset.models[0].first_collision_group, 0);
    assert_eq!(asset.models[0].collision_group_count, 1);
    assert_eq!(asset.collision_groups.len(), 1);
    assert_eq!(asset.collision_groups[0].first_collision_mesh, 0);
    assert_eq!(asset.collision_groups[0].collision_mesh_count, 1);
    assert_eq!(asset.collision_meshes.len(), 1);
    for detail in &asset.details {
        assert!(detail.lod.is_some());
    }

    let asset = processed(one_detail(&PLANE_QUAD, &PLANE_QUAD_INDICES, 0));
    assert!(asset.collision_groups.is_empty());
    assert!(asset.models[0].node_colliders.is_empty());
    assert!(asset.collision_meshes.is_empty());
    assert!(asset.collision_vertices.is_empty());
    assert!(asset.collision_indices.is_empty());

    let compound = single_mesh_content(
        "wall",
        vec![(0, vec![source_primitive(&TRIANGLE, &[0, 1, 2], 0)])],
        vec![default_material()],
    );
    let asset = processed(collided(
        compound,
        vec![
            hull(&CUBE, &CUBE_INDICES),
            hull(&DENTED_CUBE, &DENTED_CUBE_INDICES),
            hull(&CUBE, &CUBE_INDICES),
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

fn node_content(name: &str) -> NodeContent {
    NodeContent {
        name: name.to_owned(),
        transform: NodeAssetTransform {
            translate: [0.0, 0.0, 0.0],
            rotate: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0, 1.0, 1.0],
        },
        children: Vec::new(),
    }
}

fn mesh_content(name: &str, details: Vec<(u8, Vec<PrimitiveContent>)>) -> MeshContent {
    MeshContent {
        name: name.to_owned(),
        details: details
            .into_iter()
            .map(|(threshold, primitives)| DetailContent {
                threshold: Threshold::new(threshold).expect("the fixture threshold is in range"),
                primitives: Some(primitives),
            })
            .collect(),
    }
}

fn ranged_content() -> GeometryContent {
    let mut far = CUBE;
    for vertex in &mut far {
        vertex[0] += 10.0;
    }
    let wall = mesh_content(
        "wall",
        vec![
            (
                50,
                vec![source_primitive(&PLANE_QUAD, &PLANE_QUAD_INDICES, 0)],
            ),
            (0, vec![source_primitive(&TRIANGLE, &[0, 1, 2], 0)]),
        ],
    );
    GeometryContent {
        models: vec![
            ModelContent {
                name: String::from("A"),
                roots: vec![0],
                nodes: vec![node_content("A")],
                node_meshes: vec![(0, 0), (0, 1)],
                node_colliders: vec![(0, 0)],
                meshes: vec![
                    wall,
                    mesh_content(
                        "floor",
                        vec![(
                            0,
                            vec![source_primitive(&PLANE_QUAD, &PLANE_QUAD_INDICES, 0)],
                        )],
                    ),
                ],
                colliders: vec![ColliderContent {
                    hulls: vec![hull(&CUBE, &CUBE_INDICES), hull(&far, &CUBE_INDICES)],
                }],
            },
            ModelContent {
                name: String::from("B"),
                roots: vec![0],
                nodes: vec![node_content("B")],
                node_meshes: vec![(0, 0)],
                node_colliders: Vec::new(),
                colliders: Vec::new(),
                meshes: vec![mesh_content(
                    "wall",
                    vec![(0, vec![source_primitive(&TRIANGLE, &[0, 1, 2], 0)])],
                )],
            },
        ],
        materials: vec![default_material()],
    }
}

fn forest_content() -> GeometryContent {
    let mut group = node_content("group");
    group.children = vec![1, 2, 3];
    GeometryContent {
        models: vec![ModelContent {
            name: String::from("forest"),
            roots: vec![0],
            nodes: vec![
                group,
                node_content("leaf"),
                node_content("empty"),
                node_content("double"),
            ],
            node_meshes: vec![(1, 0), (3, 0), (3, 1)],
            node_colliders: Vec::new(),
            colliders: Vec::new(),
            meshes: vec![
                mesh_content(
                    "wall",
                    vec![(
                        0,
                        vec![source_primitive(&PLANE_QUAD, &PLANE_QUAD_INDICES, 0)],
                    )],
                ),
                mesh_content(
                    "floor",
                    vec![(0, vec![source_primitive(&TRIANGLE, &[0, 1, 2], 0)])],
                ),
            ],
        }],
        materials: vec![default_material()],
    }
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

fn assert_one_owner(asset: &GeometryAsset) {
    let model_ranges = asset
        .models
        .iter()
        .map(|model| (model.first_mesh, model.mesh_count))
        .collect::<Vec<_>>();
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
    let group_ranges = asset
        .models
        .iter()
        .map(|model| (model.first_collision_group, model.collision_group_count))
        .collect::<Vec<_>>();

    assert_eq!(
        covered_once(asset.meshes.len(), &model_ranges),
        vec![1; asset.meshes.len()]
    );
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
    assert_eq!(
        covered_once(asset.collision_groups.len(), &group_ranges),
        vec![1; asset.collision_groups.len()]
    );
    assert_eq!(asset.bounds.len(), asset.meshes.len());
    assert_eq!(asset.meshlet_bounds.len(), asset.meshlets.len());
}

#[test]
fn ranges_have_one_owner() {
    let asset = processed(ranged_content());

    assert_eq!(asset.models.len(), 2);
    assert_eq!(asset.meshes.len(), 3);
    assert_eq!(asset.details.len(), 4);

    let model_ranges = asset
        .models
        .iter()
        .map(|model| (model.first_mesh, model.mesh_count))
        .collect::<Vec<_>>();
    assert_eq!(model_ranges, vec![(0, 2), (2, 1)]);
    assert_eq!(covered_once(asset.meshes.len(), &model_ranges), vec![1; 3]);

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
    let group_ranges = asset
        .models
        .iter()
        .map(|model| (model.first_collision_group, model.collision_group_count))
        .collect::<Vec<_>>();
    assert_eq!(group_ranges, vec![(0, 1), (1, 0)]);
    assert_eq!(
        covered_once(asset.collision_groups.len(), &group_ranges),
        vec![1; asset.collision_groups.len()]
    );
    assert_eq!(asset.models[0].node_colliders, vec![(0, 0)]);
    assert_eq!(asset.models[1].collision_group_count, 0);
    assert!(asset.models[1].node_colliders.is_empty());
    assert_eq!(asset.bounds.len(), asset.meshes.len());
    assert_eq!(asset.meshlet_bounds.len(), asset.meshlets.len());
    assert_one_owner(&asset);

    let (vfs, io) = writable_vfs();
    let path = save(&vfs, &io, "/models/ranged.glb", ranged_scene());
    let imported = import_and_load(&vfs, &io, &path, &GeometryImportSettings::default());

    assert_eq!(imported.models.len(), 2);
    assert_eq!(imported.meshes.len(), 3);
    assert_eq!(imported.details.len(), 4);
    assert_eq!(imported.models[0].mesh_count, 2);
    assert_eq!(imported.models[1].mesh_count, 1);
    assert_eq!(imported.collision_meshes.len(), 1);
    assert_one_owner(&imported);
}

#[test]
fn node_links_form_a_forest() {
    let asset = processed(forest_content());
    let model = &asset.models[0];
    let none = NodeAsset::NONE;

    assert_eq!(model.roots, vec![0]);
    assert_eq!(model.nodes.len(), 4);
    assert_eq!(
        (model.nodes[0].first_child, model.nodes[0].next_sibling),
        (1, none)
    );
    assert_eq!(
        (model.nodes[1].first_child, model.nodes[1].next_sibling),
        (none, 2)
    );
    assert_eq!(
        (model.nodes[2].first_child, model.nodes[2].next_sibling),
        (none, 3)
    );
    assert_eq!(
        (model.nodes[3].first_child, model.nodes[3].next_sibling),
        (none, none)
    );
    assert_eq!(model.node_names, vec!["group", "leaf", "empty", "double"]);
    assert_eq!(model.transformations.len(), 4);
    assert_eq!(model.first_mesh, 0);
    assert_eq!(model.mesh_count, 2);
    assert_eq!(model.node_meshes, vec![(1, 0), (3, 0), (3, 1)]);

    let mut visits = vec![0u32; model.nodes.len()];
    let mut pending = model.roots.clone();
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

#[test]
fn mesh_bounds_cover_all_details() {
    let near = source_primitive(&SPREAD, &[0, 1, 2], 0);
    let far = source_primitive(&LARGE, &[0, 1, 2], 0);
    let asset = processed(single_mesh_content(
        "bounded",
        vec![(50, vec![near.clone()]), (0, vec![far.clone()])],
        vec![default_material()],
    ));

    assert_eq!(asset.bounds.len(), 1);
    let bounds = asset.bounds[0];
    assert!(bounds.center.iter().all(|component| component.is_finite()));
    assert!(bounds.radius > 0.0);
    for primitive in [&near, &far] {
        for vertex in &primitive.vertices {
            assert!(
                distance(bounds.center, vertex.position) <= bounds.radius + 1e-3,
                "{:?} is outside the bounds sphere of {:?} with radius {}",
                vertex.position,
                bounds.center,
                bounds.radius
            );
        }
    }

    let (vfs, io) = writable_vfs();
    let path = save(&vfs, &io, "/models/detail-chain.glb", detail_chain());
    let asset = import_and_load(&vfs, &io, &path, &GeometryImportSettings::default());

    assert_eq!(asset.bounds.len(), 1);
    assert_eq!(asset.details.len(), 2);
    let bounds = asset.bounds[0];
    assert!(bounds.center.iter().all(|component| component.is_finite()));
    assert!(
        bounds.radius > 10.0,
        "the bounds radius {} does not reach the far detail level",
        bounds.radius
    );
    let mut vertices = 0;
    for detail in 0..asset.details.len() {
        if asset.details[detail].lod.is_none() {
            continue;
        }
        let lod = detail_lod(&asset, detail);
        for meshlet in meshlets_of(&asset, detail) {
            for offset in 0..window_of(&asset, *meshlet) {
                let position = stored_position(&asset, lod, meshlet.first_vertex as usize + offset);
                assert!(
                    distance(bounds.center, position) <= bounds.radius + 1e-3,
                    "{position:?} is outside the bounds sphere of {:?} with radius {}",
                    bounds.center,
                    bounds.radius
                );
                vertices += 1;
            }
        }
    }
    assert!(vertices >= 6, "both detail levels are checked");
}

#[test]
#[should_panic(expected = "detail thresholds")]
fn the_check_rejects_equal_detail_thresholds() {
    let primitive = source_primitive(&PLANE_QUAD, &PLANE_QUAD_INDICES, 0);
    let content = single_mesh_content(
        "mesh",
        vec![(50, vec![primitive.clone()]), (50, vec![primitive])],
        vec![default_material()],
    );

    let _ = processed(content);
}

#[test]
#[should_panic(expected = "two parents or a link cycle")]
fn the_check_rejects_a_duplicate_child_link() {
    let mut group = node_content("group");
    group.children = vec![1, 1];
    let content = GeometryContent {
        models: vec![ModelContent {
            name: String::from("cycle"),
            roots: vec![0],
            nodes: vec![group, node_content("leaf")],
            node_meshes: vec![(1, 0)],
            node_colliders: Vec::new(),
            colliders: Vec::new(),
            meshes: vec![mesh_content(
                "wall",
                vec![(
                    0,
                    vec![source_primitive(&PLANE_QUAD, &PLANE_QUAD_INDICES, 0)],
                )],
            )],
        }],
        materials: vec![default_material()],
    };

    let _ = processed(content);
}

// ---------------------------------------------------------------------------
// The content processor: one model per root of the neutral content.
// ---------------------------------------------------------------------------

const CONTENT_SOURCE: &str = "/models/thing.glb";

fn content_source() -> VfsPath {
    VfsPath::new(CONTENT_SOURCE).unwrap()
}

fn content_index(value: usize) -> u32 {
    u32::try_from(value).expect("the fixture has few items")
}

struct ContentFixture {
    roots: Vec<u32>,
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

    fn node(&mut self, name: &str) -> u32 {
        self.nodes.push(Node {
            name: name.to_owned(),
            translate: [0.0; 3],
            rotate: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            children: Vec::new(),
            geometry: None,
        });
        content_index(self.nodes.len() - 1)
    }

    fn mesh_node(&mut self, name: &str, geometry: u32) -> u32 {
        let node = self.node(name);
        self.nodes[node as usize].geometry = Some(geometry);
        node
    }

    fn children(&mut self, parent: u32, children: &[u32]) {
        self.nodes[parent as usize].children = children.to_vec();
    }

    fn roots(&mut self, roots: &[u32]) {
        self.roots = roots.to_vec();
    }

    fn translate(&mut self, node: u32, translate: [f32; 3]) {
        self.nodes[node as usize].translate = translate;
    }

    fn geometry(&mut self, primitives: Vec<Primitive>) -> u32 {
        self.geometries.push(Geometry { primitives });
        content_index(self.geometries.len() - 1)
    }

    fn material(&mut self, material: Material) -> u32 {
        self.materials.push(material);
        content_index(self.materials.len() - 1)
    }

    fn image(&mut self, name: &str, data: ImageData) -> u32 {
        self.images.push(Image {
            name: name.to_owned(),
            data,
        });
        content_index(self.images.len() - 1)
    }

    fn build(self) -> Content {
        Content {
            source: content_source(),
            roots: self.roots,
            nodes: self.nodes,
            geometries: self.geometries,
            materials: self.materials,
            images: self.images,
        }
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
    material: Option<u32>,
) -> Primitive {
    Primitive {
        material,
        positions: positions.to_vec(),
        normals: Some(vec![[0.0, 1.0, 0.0]; positions.len()]),
        uv_sets: vec![
            positions
                .iter()
                .map(|position| [position[0], position[2]])
                .collect(),
        ],
        indices: indices.map(<[u32]>::to_vec),
    }
}

fn triangle_geometry(fixture: &mut ContentFixture) -> u32 {
    fixture.geometry(vec![content_primitive(&TRIANGLE, Some(&[0, 1, 2]), None)])
}

fn process_content(content: Content) -> Result<GeometryAsset, Rejection> {
    GeometryProcessor::new(GeometryImportSettings::default()).process(content)
}

fn packed(content: Content) -> GeometryAsset {
    process_content(content).expect("the content is processable")
}

#[test]
fn two_roots_with_one_name_fail() {
    let mut fixture = ContentFixture::new();
    let geometry = triangle_geometry(&mut fixture);
    let first = fixture.mesh_node("A", geometry);
    let second = fixture.mesh_node("A", geometry);
    fixture.roots(&[first, second]);

    assert_eq!(
        process_content(fixture.build()).unwrap_err(),
        Rejection::DuplicateModelName {
            name: String::from("A"),
        }
    );
}

#[test]
fn a_group_node_and_a_mesh_node_form_one_forest() {
    let mut fixture = ContentFixture::new();
    let geometry = triangle_geometry(&mut fixture);
    let leaf = fixture.mesh_node("leaf", geometry);
    let empty = fixture.node("empty");
    let group = fixture.node("group");
    fixture.children(group, &[leaf, empty]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    assert_eq!(asset.model_names, vec!["group"]);
    let model = &asset.models[0];
    assert_eq!(model.node_names, vec!["group", "leaf", "empty"]);
    assert_eq!(model.roots, vec![0]);
    assert_eq!(model.node_meshes, vec![(1, 0)]);

    let mut visits = vec![0u32; model.nodes.len()];
    let mut pending = model.roots.clone();
    while let Some(node) = pending.pop() {
        visits[node as usize] += 1;
        let mut sibling = model.nodes[node as usize].first_child;
        while sibling != NodeAsset::NONE {
            pending.push(sibling);
            sibling = model.nodes[sibling as usize].next_sibling;
        }
    }
    assert_eq!(visits, vec![1, 1, 1]);
}

#[test]
fn equal_materials_stay_two_materials() {
    let mut fixture = ContentFixture::new();
    let first = fixture.material(content_material("shared"));
    let second = fixture.material(content_material("shared"));
    let geometry = fixture.geometry(vec![
        content_primitive(&TRIANGLE, Some(&[0, 1, 2]), Some(first)),
        content_primitive(&TRIANGLE, Some(&[0, 1, 2]), Some(second)),
    ]);
    let node = fixture.mesh_node("pair", geometry);
    fixture.roots(&[node]);

    let asset = packed(fixture.build());

    assert_eq!(asset.materials.len(), 2);
    assert_eq!(
        asset.material_names,
        vec![String::from("shared"), String::from("shared")]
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
fn a_material_with_every_field_round_trips() {
    let mut fixture = ContentFixture::new();
    let image = fixture.image("albedo", ImageData::Embedded(vec![1, 2, 3]));
    let material = fixture.material(Material {
        base_color: [0.25, 0.5, 0.75, 1.0],
        metallic: 0.25,
        roughness: 0.5,
        emissive_color: [0.1, 0.2, 0.3],
        emissive_power: 2.5,
        base_color_map: Some(image),
        ..content_material("painted")
    });
    let geometry = fixture.geometry(vec![content_primitive(
        &TRIANGLE,
        Some(&[0, 1, 2]),
        Some(material),
    )]);
    let node = fixture.mesh_node("painted", geometry);
    fixture.roots(&[node]);

    let asset = packed(fixture.build());

    assert_eq!(asset.material_names, vec![String::from("painted")]);
    let record = &asset.materials[0];
    assert_eq!(record.base_color, [0.25, 0.5, 0.75, 1.0]);
    assert_eq!(record.metallic, 0.25);
    assert_eq!(record.roughness, 0.5);
    assert_eq!(record.emissive_color, [0.1, 0.2, 0.3]);
    assert_eq!(record.emissive_power, 2.5);
    assert_eq!(
        record.base_color_map,
        Some(map_id(&content_source(), 0, ImageAssetPurpose::Texture))
    );
    assert!(record.metallic_roughness_map.is_none());
    assert!(record.normal_map.is_none());
    assert!(record.occlusion_map.is_none());
    assert!(record.emissive_map.is_none());
}

#[test]
fn a_primitive_without_a_material_draws_with_the_default() {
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
fn an_unavailable_image_keeps_the_identifier() {
    let mut fixture = ContentFixture::new();
    let path = VfsPath::new("/models/missing.png").unwrap();
    let image = fixture.image("missing", ImageData::File(path.clone()));
    let material = fixture.material(Material {
        base_color_map: Some(image),
        ..content_material("textured")
    });
    let geometry = fixture.geometry(vec![content_primitive(
        &TRIANGLE,
        Some(&[0, 1, 2]),
        Some(material),
    )]);
    let node = fixture.mesh_node("textured", geometry);
    fixture.roots(&[node]);

    let asset = packed(fixture.build());

    assert_eq!(asset.material_names, vec![String::from("textured")]);
    assert_eq!(
        asset.materials[0].base_color_map,
        Some(
            ImageAssetId::new(ImageAssetPath::File(path), ImageAssetPurpose::Texture)
                .with_mips(true)
        )
    );
}

#[test]
fn two_nodes_on_one_geometry_share_one_mesh() {
    let mut fixture = ContentFixture::new();
    let geometry = triangle_geometry(&mut fixture);
    let first = fixture.mesh_node("wall", geometry);
    let second = fixture.mesh_node("wall_front", geometry);
    let group = fixture.node("group");
    fixture.children(group, &[first, second]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    assert_eq!(asset.meshes.len(), 1);
    assert_eq!(asset.mesh_names, vec!["wall"]);
    assert_eq!(asset.models[0].node_meshes, vec![(1, 0), (2, 0)]);
}

#[test]
fn a_translated_node_does_not_bake() {
    let mut fixture = ContentFixture::new();
    let geometry = triangle_geometry(&mut fixture);
    let first = fixture.mesh_node("wall", geometry);
    let second = fixture.mesh_node("wall_front", geometry);
    fixture.translate(second, [10.0, 0.0, 0.0]);
    let group = fixture.node("group");
    fixture.children(group, &[first, second]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    assert_eq!(asset.meshes.len(), 1);
    let model = &asset.models[0];
    assert_eq!(model.transformations[1].translate, [0.0, 0.0, 0.0]);
    assert_eq!(model.transformations[2].translate, [10.0, 0.0, 0.0]);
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
    let high = fixture.mesh_node("a-50", high_geometry);
    let low = fixture.mesh_node("a", low_geometry);
    let group = fixture.node("group");
    fixture.children(group, &[low, high]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    assert_eq!(
        asset
            .details
            .iter()
            .map(|detail| detail.threshold)
            .collect::<Vec<_>>(),
        vec![50, 0]
    );
    assert!(asset.details.iter().all(|detail| detail.lod.is_some()));
    assert_eq!(asset.meshes.len(), 1);
    assert_eq!(asset.mesh_names, vec!["a"]);
    let model = &asset.models[0];
    assert_eq!(model.node_names, vec!["group", "a"]);
    assert_eq!(model.node_meshes, vec![(1, 0)]);
}

#[test]
fn an_empty_level_is_legal_only_last() {
    let mut accepted = ContentFixture::new();
    let high_geometry = triangle_geometry(&mut accepted);
    let empty_geometry = accepted.geometry(Vec::new());
    let high = accepted.mesh_node("a-50", high_geometry);
    let low = accepted.mesh_node("a", empty_geometry);
    let group = accepted.node("group");
    accepted.children(group, &[high, low]);
    accepted.roots(&[group]);

    let asset = packed(accepted.build());

    assert_eq!(asset.details.len(), 2);
    assert_eq!(asset.details[0].threshold, 50);
    assert!(asset.details[0].lod.is_some());
    assert_eq!(asset.details[1].threshold, 0);
    assert!(asset.details[1].lod.is_none());

    let mut rejected = ContentFixture::new();
    let empty_geometry = rejected.geometry(Vec::new());
    let high_geometry = triangle_geometry(&mut rejected);
    let high = rejected.mesh_node("a-50", empty_geometry);
    let low = rejected.mesh_node("a", high_geometry);
    let group = rejected.node("group");
    rejected.children(group, &[high, low]);
    rejected.roots(&[group]);

    assert_eq!(
        process_content(rejected.build()).unwrap_err(),
        Rejection::EmptyDetailLevel {
            mesh: String::from("a"),
            threshold: 50,
        }
    );
}

#[test]
fn two_members_with_one_threshold_fail() {
    let mut fixture = ContentFixture::new();
    let first_geometry = triangle_geometry(&mut fixture);
    let second_geometry = triangle_geometry(&mut fixture);
    let first = fixture.mesh_node("a-50", first_geometry);
    let second = fixture.mesh_node("a-50", second_geometry);
    let group = fixture.node("group");
    fixture.children(group, &[first, second]);
    fixture.roots(&[group]);

    assert_eq!(
        process_content(fixture.build()).unwrap_err(),
        Rejection::DuplicateDetailThreshold {
            mesh: String::from("a"),
            threshold: 50,
        }
    );
}

#[test]
fn a_folded_member_must_share_the_transform() {
    let mut fixture = ContentFixture::new();
    let low_geometry = triangle_geometry(&mut fixture);
    let high_geometry = triangle_geometry(&mut fixture);
    let low = fixture.mesh_node("a", low_geometry);
    let high = fixture.mesh_node("a-50", high_geometry);
    fixture.translate(high, [0.0, 1.0, 0.0]);
    let group = fixture.node("group");
    fixture.children(group, &[low, high]);
    fixture.roots(&[group]);

    assert_eq!(
        process_content(fixture.build()).unwrap_err(),
        Rejection::DetailTransformMismatch {
            object: String::from("a"),
            mesh: String::from("a"),
        }
    );
}

#[test]
fn a_folded_member_must_have_no_children() {
    let mut fixture = ContentFixture::new();
    let low_geometry = triangle_geometry(&mut fixture);
    let high_geometry = triangle_geometry(&mut fixture);
    let child = fixture.node("child");
    let low = fixture.mesh_node("a", low_geometry);
    fixture.children(low, &[child]);
    let high = fixture.mesh_node("a-50", high_geometry);
    let group = fixture.node("group");
    fixture.children(group, &[low, high]);
    fixture.roots(&[group]);

    assert_eq!(
        process_content(fixture.build()).unwrap_err(),
        Rejection::DetailHasChildren {
            object: String::from("a"),
        }
    );
}

#[test]
fn no_detail_level_is_generated() {
    let mut fixture = ContentFixture::new();
    let geometry = triangle_geometry(&mut fixture);
    let node = fixture.mesh_node("wall", geometry);
    fixture.roots(&[node]);

    let asset = packed(fixture.build());

    assert_eq!(asset.details.len(), 1);
    assert_eq!(asset.details[0].threshold, 0);
    assert!(asset.details[0].lod.is_some());
}

fn packed_bytes(content: Content) -> Vec<u8> {
    let (vfs, io) = writable_vfs();
    let asset = packed(content);
    let id = GeometryAssetId::new(
        content_source(),
        GeometryImportSettings::default().fingerprint(),
    );
    io.block_on(save_asset(&vfs, id, asset)).unwrap();
    stored_payload(&vfs, &io)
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

#[test]
fn a_missing_normal_gets_the_default_normal() {
    let mut fixture = ContentFixture::new();
    let mut primitive = content_primitive(&TRIANGLE, Some(&[0, 1, 2]), None);
    primitive.normals = None;
    let geometry = fixture.geometry(vec![primitive]);
    let node = fixture.mesh_node("flat", geometry);
    fixture.roots(&[node]);

    let asset = packed(fixture.build());

    assert_eq!(asset.attributes.len(), TRIANGLE.len());
    for attributes in &asset.attributes {
        let normal = oct_decode(attributes.normal);
        assert!(
            (0..3).all(|axis| (normal[axis] - [0.0, 1.0, 0.0][axis]).abs() <= 2.0 / 32767.0),
            "the stored normal {normal:?} is not the default normal"
        );
    }
}

#[test]
fn uv_set_zero_is_the_one_used() {
    let mut fixture = ContentFixture::new();
    let mut primitive = content_primitive(&TRIANGLE, Some(&[0, 1, 2]), None);
    primitive.uv_sets = vec![UVS.to_vec(), vec![[0.5, 0.5], [0.25, 0.25], [0.125, 0.125]]];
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
    let wall = fixture.mesh_node("wall", visual);
    let first = fixture.mesh_node("COL-wall-a", hull);
    let second = fixture.mesh_node("COL-wall-b", hull);
    fixture.translate(second, [10.0, 0.0, 0.0]);
    let group = fixture.node("group");
    fixture.children(group, &[wall, first, second]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    assert_eq!(asset.collision_groups.len(), 1);
    assert_eq!(asset.collision_groups[0].collision_mesh_count, 1);
    assert_eq!(asset.collision_meshes.len(), 1);
    assert_eq!(asset.models[0].node_colliders, vec![(2, 0), (3, 0)]);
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
fn a_collision_object_is_never_a_root() {
    let mut fixture = ContentFixture::new();
    let hull = fixture.geometry(vec![cube_hull_primitive()]);
    let root = fixture.mesh_node("COL-wall", hull);
    fixture.roots(&[root]);

    assert_eq!(
        process_content(fixture.build()).unwrap_err(),
        Rejection::CollisionIsRoot {
            object: String::from("COL-wall"),
        }
    );
}

#[test]
fn a_collision_object_with_children_fails() {
    let mut fixture = ContentFixture::new();
    let visual = triangle_geometry(&mut fixture);
    let hull = fixture.geometry(vec![cube_hull_primitive()]);
    let wall = fixture.mesh_node("wall", visual);
    let collision = fixture.mesh_node("COL-wall", hull);
    let child = fixture.node("child");
    fixture.children(collision, &[child]);
    let group = fixture.node("group");
    fixture.children(group, &[wall, collision]);
    fixture.roots(&[group]);

    assert_eq!(
        process_content(fixture.build()).unwrap_err(),
        Rejection::CollisionHasChildren {
            object: String::from("COL-wall"),
        }
    );
}

#[test]
fn a_collision_object_without_a_mesh_fails() {
    let mut fixture = ContentFixture::new();
    let visual = triangle_geometry(&mut fixture);
    let wall = fixture.mesh_node("wall", visual);
    let collision = fixture.node("COL-wall");
    let group = fixture.node("group");
    fixture.children(group, &[wall, collision]);
    fixture.roots(&[group]);

    assert_eq!(
        process_content(fixture.build()).unwrap_err(),
        Rejection::CollisionWithoutMesh {
            object: String::from("COL-wall"),
        }
    );
}

#[test]
fn a_collision_object_without_triangles_fails() {
    let mut fixture = ContentFixture::new();
    let visual = triangle_geometry(&mut fixture);
    let wall = fixture.mesh_node("wall", visual);
    let empty = fixture.geometry(Vec::new());
    let collision = fixture.mesh_node("COL-wall", empty);
    let group = fixture.node("group");
    fixture.children(group, &[wall, collision]);
    fixture.roots(&[group]);

    assert_eq!(
        process_content(fixture.build()).unwrap_err(),
        Rejection::CollisionWithoutTriangles {
            object: String::from("COL-wall"),
        }
    );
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
    let wall = fixture.mesh_node("wall", visual);
    let collision = fixture.mesh_node("COL-wall", hull);
    let group = fixture.node("group");
    fixture.children(group, &[wall, collision]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    assert_eq!(asset.models[0].node_colliders, vec![(2, 0)]);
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
fn a_collision_object_is_never_resolved_to_a_mesh() {
    let mut fixture = ContentFixture::new();
    let visual = triangle_geometry(&mut fixture);
    let hull = fixture.geometry(vec![cube_hull_primitive()]);
    let wall = fixture.mesh_node("wall", visual);
    let collision = fixture.mesh_node("COL-wall", hull);
    let group = fixture.node("group");
    fixture.children(group, &[wall, collision]);
    fixture.roots(&[group]);

    let asset = packed(fixture.build());

    assert_eq!(asset.meshes.len(), 1);
    assert_eq!(asset.mesh_names, vec!["wall"]);
    let model = &asset.models[0];
    assert_eq!(model.node_names, vec!["group", "wall", "COL-wall"]);
    assert_eq!(model.node_meshes, vec![(1, 0)]);
    assert_eq!(model.node_colliders, vec![(2, 0)]);
}
