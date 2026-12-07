use assets::{
    CollisionMeshAsset, DetailRecord, GeometryAsset, GeometryAssetBuilder, GeometryAssetId,
    GlbImageSelector, GpuPackedStaticVertexAttributes, GpuPackedStaticVertexPosition, ImageAssetId,
    ImageAssetPath, ImageAssetPurpose, MaterialAsset, MaterialRecord, MeshBoundsAsset,
    MeshLodAsset, MeshRecord, MeshletAsset, MeshletAssetBounds, MeshletRecord, ModelRecord,
    NodeAsset, NodeAssetTransform, Threshold, load_asset, oct_decode, oct_encode, save_asset,
};
use assets_pipeline::{
    AssetImportError, AssetPipelineError, PrimitiveMode, Rejection, UnsupportedFeature,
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
    accessor::{ComponentType, GenericComponentType, IndexComponentType, Type, sparse},
    buffer,
    mesh::{Mode, Semantic},
    scene,
    validation::{Checked, USize64},
};
use std::{collections::BTreeMap, f32::consts::FRAC_1_SQRT_2, num::NonZeroUsize, sync::Arc};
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

    fn external(uri: &str) -> Self {
        let mut fixture = Self::new();
        fixture.external = Some(uri.to_owned());
        fixture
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

    fn sparse_vec3(
        &mut self,
        count: usize,
        indices: &[u16],
        values: &[[f32; 3]],
    ) -> Index<Accessor> {
        let mut index_data = Vec::with_capacity(indices.len() * 2);
        for index in indices {
            index_data.extend_from_slice(&index.to_le_bytes());
        }
        let index_view = self.view(&index_data);
        let value_view = self.view(&floats(
            values.iter().flat_map(|value| value.iter().copied()),
        ));
        let sparse = sparse::Sparse {
            count: USize64::from(indices.len()),
            indices: sparse::Indices {
                buffer_view: index_view,
                byte_offset: USize64::from(0usize),
                component_type: Checked::Valid(IndexComponentType(ComponentType::U16)),
                extensions: None,
                extras: Default::default(),
            },
            values: sparse::Values {
                buffer_view: value_view,
                byte_offset: USize64::from(0usize),
                extensions: None,
                extras: Default::default(),
            },
            extensions: None,
            extras: Default::default(),
        };
        let bounds = bounds(values.iter().copied().chain([[0.0; 3]]));
        self.push_accessor(None, count, Type::Vec3, bounds, Some(sparse))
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

    fn triangle_mesh(&mut self) -> Index<json::mesh::Mesh> {
        let primitive = self.primitive(PrimitiveData {
            positions: &TRIANGLE,
            normals: Some(&NORMALS),
            indices: Some(&[0, 1, 2]),
            ..Default::default()
        });
        self.mesh("triangle", vec![primitive])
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

    fn scale(&mut self, node: Index<scene::Node>, value: [f32; 3]) {
        self.root.nodes[node.value()].scale = Some(value);
    }

    fn translate(&mut self, node: Index<scene::Node>, value: [f32; 3]) {
        self.root.nodes[node.value()].translation = Some(value);
    }

    fn rotate(&mut self, node: Index<scene::Node>, value: [f32; 4]) {
        self.root.nodes[node.value()].rotation = Some(scene::UnitQuaternion(value));
    }

    fn matrix(&mut self, node: Index<scene::Node>, value: [f32; 16]) {
        self.root.nodes[node.value()].matrix = Some(value);
    }

    fn skin(&mut self, joints: &[Index<scene::Node>]) -> Index<json::Skin> {
        self.root.push(json::Skin {
            extensions: None,
            extras: Default::default(),
            inverse_bind_matrices: None,
            joints: joints.to_vec(),
            name: Some(String::from("skin")),
            skeleton: None,
        })
    }

    fn animation(&mut self, target: Index<scene::Node>) -> Index<json::Animation> {
        let times = self.accessor(&floats([0.0, 1.0].into_iter()), 2, Type::Scalar, None);
        let values = self.vec3(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]]);
        self.root.push(json::Animation {
            channels: vec![json::animation::Channel {
                sampler: Index::new(0),
                target: json::animation::Target {
                    node: target,
                    path: Checked::Valid(json::animation::Property::Translation),
                    extensions: None,
                    extras: Default::default(),
                },
                extensions: None,
                extras: Default::default(),
            }],
            extensions: None,
            extras: Default::default(),
            name: Some(String::from("move")),
            samplers: vec![json::animation::Sampler {
                extensions: None,
                extras: Default::default(),
                input: times,
                interpolation: Checked::Valid(json::animation::Interpolation::Linear),
                output: values,
            }],
        })
    }

    fn image(&mut self, name: &str, uri: &str) -> Index<json::Image> {
        self.root.push(json::Image {
            buffer_view: None,
            extensions: None,
            extras: Default::default(),
            mime_type: None,
            name: Some(name.to_owned()),
            uri: Some(uri.to_owned()),
        })
    }

    fn texture(&mut self, image: Index<json::Image>) -> Index<json::Texture> {
        self.root.push(json::Texture {
            extensions: None,
            extras: Default::default(),
            name: None,
            sampler: None,
            source: image,
        })
    }

    fn material(&mut self, material: json::Material) -> Index<json::Material> {
        self.root.push(material)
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

fn payload_count(vfs: &Vfs, io: &Executor) -> usize {
    match io.block_on(vfs.read_dir(&VfsPath::new("/cache").unwrap())) {
        Ok(entries) => entries.len(),
        Err(_) => 0,
    }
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

fn triangle_normal(positions: [[f32; 3]; 3]) -> [f32; 3] {
    let first = Vec3::from_array(positions[1]) - Vec3::from_array(positions[0]);
    let second = Vec3::from_array(positions[2]) - Vec3::from_array(positions[0]);
    normalized(first.cross(second).to_array())
}

fn triangle_tangent(positions: [[f32; 3]; 3], uvs: [[f32; 2]; 3]) -> [f32; 3] {
    let first = Vec3::from_array(positions[1]) - Vec3::from_array(positions[0]);
    let second = Vec3::from_array(positions[2]) - Vec3::from_array(positions[0]);
    let du_first = uvs[1][0] - uvs[0][0];
    let dv_first = uvs[1][1] - uvs[0][1];
    let du_second = uvs[2][0] - uvs[0][0];
    let dv_second = uvs[2][1] - uvs[0][1];
    let determinant = du_first * dv_second - du_second * dv_first;
    normalized(
        (first * dv_second - second * dv_first)
            .to_array()
            .map(|component| component / determinant),
    )
}

fn canonical(rotation: [f32; 4]) -> [f32; 4] {
    if rotation[3] < 0.0 {
        rotation.map(|value| -value)
    } else {
        rotation
    }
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

fn default_material_named(name: &str) -> MaterialContent {
    let mut material = default_material();
    material.name = String::from(name);
    material
}

fn assert_close(actual: &[f32], expected: &[f32]) {
    assert_eq!(actual.len(), expected.len());
    for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
        assert!(
            (actual - expected).abs() <= 1e-5,
            "component {index} is {actual} and not {expected}"
        );
    }
}

#[test]
fn missing_external_buffer_fails() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::external("geometry.bin");
    let mesh = fixture.triangle_mesh();
    let node = fixture.mesh_node("triangle", mesh);
    fixture.scene(&[node]);
    let path = save(&vfs, &io, "/models/thing.glb", fixture.glb());

    let error = import_content(&vfs, &io, &path).unwrap_err();

    assert!(matches!(error, AssetImportError::Vfs(_)));
    assert_eq!(payload_count(&vfs, &io), 0);

    let mut embedded = Fixture::new();
    let mesh = embedded.triangle_mesh();
    let node = embedded.mesh_node("triangle", mesh);
    embedded.scene(&[node]);
    let path = save(&vfs, &io, "/models/embedded.glb", embedded.glb());
    let asset = import_and_load(&vfs, &io, &path, &GeometryImportSettings::default());

    assert_eq!(asset.meshes.len(), 1);
    assert_eq!(payload_count(&vfs, &io), 1);
}

#[test]
fn model_names_are_unique() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let mesh = fixture.triangle_mesh();
    let first = fixture.mesh_node("A", mesh);
    let second = fixture.mesh_node("A", mesh);
    fixture.scene(&[first, second]);
    let path = save(&vfs, &io, "/models/duplicate.glb", fixture.glb());

    let error = import_content(&vfs, &io, &path).unwrap_err();

    match error {
        AssetImportError::Geometry(rejection) => assert_eq!(
            rejection,
            Rejection::DuplicateModelName {
                name: String::from("A"),
            }
        ),
        other => panic!("imported as {other:?}"),
    }
    assert_eq!(payload_count(&vfs, &io), 0);
}

#[test]
fn every_root_is_one_model() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let mesh = fixture.triangle_mesh();
    let first = fixture.mesh_node("A", mesh);
    let second = fixture.mesh_node("B", mesh);
    fixture.scene(&[first, second]);
    let path = save(&vfs, &io, "/models/two.glb", fixture.glb());

    let content = import_content(&vfs, &io, &path).unwrap();

    assert_eq!(content.models.len(), 2);
    assert_eq!(content.models[0].name, "A");
    assert_eq!(content.models[1].name, "B");
}

#[test]
fn unnamed_root_is_named_after_the_file() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let mesh = fixture.triangle_mesh();
    let node = fixture.mesh_node("triangle", mesh);
    fixture.root.nodes[node.value()].name = None;
    fixture.scene(&[node]);
    let path = save(&vfs, &io, "/models/thing.glb", fixture.glb());

    let content = import_content(&vfs, &io, &path).unwrap();

    assert_eq!(content.models[0].name, "thing_0");
}

#[test]
fn an_unnamed_node_is_named_after_its_source_index() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let first_mesh = fixture.triangle_mesh();
    let second_mesh = fixture.triangle_mesh();
    let first = fixture.mesh_node("first", first_mesh);
    let second = fixture.mesh_node("second", second_mesh);
    fixture.root.nodes[first.value()].name = None;
    fixture.root.nodes[second.value()].name = None;
    let group = fixture.node("group");
    fixture.children(group, &[first, second]);
    fixture.scene(&[group]);
    let path = save(&vfs, &io, "/models/unnamed.glb", fixture.glb());

    let content = import_content(&vfs, &io, &path).unwrap();
    let model = &content.models[0];

    assert_eq!(model.nodes[1].name, "unnamed_0");
    assert_eq!(model.nodes[2].name, "unnamed_1");
    assert_eq!(model.meshes.len(), 2);
    assert_eq!(model.meshes[0].name, "unnamed_0");
    assert_eq!(model.meshes[1].name, "unnamed_1");
}

#[test]
fn node_forest_is_explicit() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let mesh = fixture.triangle_mesh();
    let leaf = fixture.mesh_node("leaf", mesh);
    let empty = fixture.node("empty");
    let primitive = fixture.primitive(PrimitiveData {
        positions: &HULL_NEAR,
        indices: Some(&[0, 1, 2]),
        ..Default::default()
    });
    let hull_mesh = fixture.mesh("COL-leaf", vec![primitive]);
    let hull = fixture.mesh_node("COL-leaf", hull_mesh);
    let group = fixture.node("group");
    fixture.children(group, &[leaf, empty, hull]);
    fixture.scene(&[group]);
    let path = save(&vfs, &io, "/models/forest.glb", fixture.glb());

    let content = import_content(&vfs, &io, &path).unwrap();
    let model = &content.models[0];

    assert_eq!(model.roots, vec![0]);
    assert_eq!(model.nodes.len(), 4);
    assert_eq!(model.nodes[0].name, "group");
    assert_eq!(model.nodes[0].children, vec![1, 2, 3]);
    assert!(model.nodes[1].children.is_empty());
    assert!(model.nodes[2].children.is_empty());
    assert!(model.nodes[3].children.is_empty());
    assert_eq!(model.node_meshes, vec![(1, 0)]);
    assert_eq!(model.node_colliders, vec![(3, 0)]);
    assert_eq!(model.colliders.len(), 1);
    assert_eq!(model.meshes.len(), 1);
    assert!(
        !model.node_meshes.iter().any(|(node, _)| *node == 2)
            && !model.node_colliders.iter().any(|(node, _)| *node == 2),
        "the empty node owns a mesh or a collision group"
    );

    let mut reached = vec![0u32; model.nodes.len()];
    let mut pending = model.roots.clone();
    while let Some(node) = pending.pop() {
        reached[node as usize] += 1;
        pending.extend(model.nodes[node as usize].children.iter().copied());
    }
    assert!(reached.iter().all(|count| *count == 1));
}

#[test]
fn sparse_accessor_positions_are_read() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let positions = fixture.sparse_vec3(3, &[1], &[[4.0, 5.0, 6.0]]);
    let normals = fixture.vec3(&NORMALS);
    let mut attributes = BTreeMap::new();
    attributes.insert(Checked::Valid(Semantic::Positions), positions);
    attributes.insert(Checked::Valid(Semantic::Normals), normals);
    let primitive = json::mesh::Primitive {
        attributes,
        extensions: None,
        extras: Default::default(),
        indices: Some(fixture.indices(&[0, 1, 2])),
        material: None,
        mode: Checked::Valid(Mode::Triangles),
        targets: None,
    };
    let mesh = fixture.mesh("sparse", vec![primitive]);
    let node = fixture.mesh_node("sparse", mesh);
    fixture.scene(&[node]);
    let path = save(&vfs, &io, "/models/sparse.glb", fixture.glb());

    let content = import_content(&vfs, &io, &path).unwrap();
    let primitives = content.models[0].meshes[0].details[0]
        .primitives
        .as_ref()
        .unwrap();

    assert_eq!(primitives[0].vertices.len(), 3);
    assert_eq!(primitives[0].vertices[0].position, [0.0, 0.0, 0.0]);
    assert_eq!(primitives[0].vertices[1].position, [4.0, -6.0, 5.0]);
    assert_eq!(primitives[0].vertices[2].position, [0.0, 0.0, 0.0]);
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

fn closed_box() -> Vec<u8> {
    let mut fixture = Fixture::new();
    let primitive = fixture.primitive(PrimitiveData {
        positions: &CUBE,
        indices: Some(&CUBE_INDICES),
        ..Default::default()
    });
    let mesh = fixture.mesh("box", vec![primitive]);
    let visual = fixture.mesh_node("box", mesh);
    let hull = fixture.primitive(PrimitiveData {
        positions: &CUBE,
        indices: Some(&CUBE_INDICES),
        ..Default::default()
    });
    let hull = fixture.mesh("COL-box", vec![hull]);
    let hull = fixture.mesh_node("COL-box", hull);
    let group = fixture.node("group");
    fixture.children(group, &[visual, hull]);
    fixture.scene(&[group]);
    fixture.glb()
}

fn compound_box() -> Vec<u8> {
    let mut fixture = Fixture::new();
    let primitive = fixture.primitive(PrimitiveData {
        positions: &CUBE,
        indices: Some(&CUBE_INDICES),
        ..Default::default()
    });
    let mesh = fixture.mesh("box", vec![primitive]);
    let visual = fixture.mesh_node("box", mesh);
    let first = fixture.primitive(PrimitiveData {
        positions: &CUBE,
        indices: Some(&CUBE_INDICES),
        ..Default::default()
    });
    let first = fixture.mesh("COL-box-01", vec![first]);
    let first = fixture.mesh_node("COL-box-01", first);
    let mut far = CUBE;
    for vertex in &mut far {
        vertex[0] += 10.0;
    }
    let second = fixture.primitive(PrimitiveData {
        positions: &far,
        indices: Some(&CUBE_INDICES),
        ..Default::default()
    });
    let second = fixture.mesh("COL-box-02", vec![second]);
    let second = fixture.mesh_node("COL-box-02", second);
    let group = fixture.node("group");
    fixture.children(group, &[visual, first, second]);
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

#[test]
fn import_is_deterministic() {
    let (vfs, io) = writable_vfs();
    let path = save(&vfs, &io, "/models/quad.glb", triangle_quad());
    let settings = GeometryImportSettings::default();
    let id = GeometryAssetId::new(path.clone(), settings.fingerprint());

    let first = import(&vfs, &io, &path, &settings);
    io.block_on(save_asset(&vfs, id.clone(), first)).unwrap();
    let first_payload = stored_payload(&vfs, &io);

    let second = import(&vfs, &io, &path, &settings);
    io.block_on(save_asset(&vfs, id.clone(), second)).unwrap();
    let second_payload = stored_payload(&vfs, &io);

    assert_eq!(first_payload, second_payload);
    assert!(!first_payload.is_empty());

    let mut changed = settings.clone();
    changed.overdraw_threshold = 1.5;
    let changed_id = GeometryAssetId::new(path.clone(), changed.fingerprint());

    assert_eq!(changed_id.source(), &path);
    assert_eq!(id.source(), &path);
    assert_ne!(changed_id, id);
    assert_ne!(changed_id.settings(), id.settings());
}

fn skin_glb() -> Vec<u8> {
    let mut fixture = Fixture::new();
    let mesh = fixture.triangle_mesh();
    let joint = fixture.node("joint");
    let skin = fixture.skin(&[joint]);
    let node = fixture.mesh_node("skinned", mesh);
    fixture.root.nodes[node.value()].skin = Some(skin);
    fixture.scene(&[node]);
    fixture.glb()
}

fn morph_glb() -> Vec<u8> {
    let mut fixture = Fixture::new();
    triangle_scene(
        &mut fixture,
        PrimitiveData {
            positions: &TRIANGLE,
            normals: Some(&NORMALS),
            indices: Some(&[0, 1, 2]),
            morph: true,
            ..Default::default()
        },
    );
    fixture.glb()
}

fn animation_glb() -> Vec<u8> {
    let mut fixture = Fixture::new();
    let mesh = fixture.triangle_mesh();
    let node = fixture.mesh_node("animated", mesh);
    fixture.animation(node);
    fixture.scene(&[node]);
    fixture.glb()
}

fn mode_glb(mode: Mode) -> Vec<u8> {
    let mut fixture = Fixture::new();
    triangle_scene(
        &mut fixture,
        PrimitiveData {
            positions: &TRIANGLE,
            normals: Some(&NORMALS),
            indices: Some(&[0, 1, 2]),
            mode: Some(mode),
            ..Default::default()
        },
    );
    fixture.glb()
}

fn matrix_glb(matrix: [f32; 16]) -> Vec<u8> {
    let mut fixture = Fixture::new();
    let mesh = fixture.triangle_mesh();
    let node = fixture.mesh_node("transformed", mesh);
    fixture.matrix(node, matrix);
    fixture.scene(&[node]);
    fixture.glb()
}

fn zero_scale_glb() -> Vec<u8> {
    let mut fixture = Fixture::new();
    let mesh = fixture.triangle_mesh();
    let node = fixture.mesh_node("scaled", mesh);
    fixture.scale(node, [1.0, 0.0, 1.0]);
    fixture.scene(&[node]);
    fixture.glb()
}

fn second_uv_glb() -> Vec<u8> {
    let mut fixture = Fixture::new();
    triangle_scene(
        &mut fixture,
        PrimitiveData {
            positions: &TRIANGLE,
            normals: Some(&NORMALS),
            uvs: Some(&UVS),
            second_uvs: Some(&UVS),
            indices: Some(&[0, 1, 2]),
            ..Default::default()
        },
    );
    fixture.glb()
}

fn normal_map_glb(uvs: Option<&[[f32; 2]]>) -> Vec<u8> {
    let mut fixture = Fixture::new();
    let image = fixture.image("normal", "normal.png");
    let texture = fixture.texture(image);
    let material = fixture.material(json::Material {
        normal_texture: Some(json::material::NormalTexture {
            index: texture,
            scale: 1.0,
            tex_coord: 0,
            extensions: None,
            extras: Default::default(),
        }),
        ..Default::default()
    });
    triangle_scene(
        &mut fixture,
        PrimitiveData {
            positions: &TRIANGLE,
            normals: Some(&NORMALS),
            uvs,
            indices: Some(&[0, 1, 2]),
            material: Some(material),
            ..Default::default()
        },
    );
    fixture.glb()
}

fn texture_transform_glb() -> Vec<u8> {
    let mut fixture = Fixture::new();
    fixture.root.extensions_used = vec![String::from("KHR_texture_transform")];
    let image = fixture.image("albedo", "albedo.png");
    let texture = fixture.texture(image);
    let material = fixture.material(json::Material {
        pbr_metallic_roughness: json::material::PbrMetallicRoughness {
            base_color_texture: Some(json::texture::Info {
                index: texture,
                tex_coord: 0,
                extensions: Some(json::extensions::texture::Info {
                    texture_transform: Some(json::extensions::texture::TextureTransform::default()),
                    others: Default::default(),
                }),
                extras: Default::default(),
            }),
            ..Default::default()
        },
        ..Default::default()
    });
    triangle_scene(
        &mut fixture,
        PrimitiveData {
            positions: &TRIANGLE,
            normals: Some(&NORMALS),
            uvs: Some(&UVS),
            indices: Some(&[0, 1, 2]),
            material: Some(material),
            ..Default::default()
        },
    );
    fixture.glb()
}

#[test]
fn unsupported_features_fail() {
    let cases = [
        (UnsupportedFeature::Skins, "skins", skin_glb()),
        (
            UnsupportedFeature::MorphTargets,
            "morph targets",
            morph_glb(),
        ),
        (
            UnsupportedFeature::Animations,
            "animations",
            animation_glb(),
        ),
        (
            UnsupportedFeature::PrimitiveMode(PrimitiveMode::Points),
            "points",
            mode_glb(Mode::Points),
        ),
        (
            UnsupportedFeature::PrimitiveMode(PrimitiveMode::Lines),
            "lines",
            mode_glb(Mode::Lines),
        ),
        (
            UnsupportedFeature::PrimitiveMode(PrimitiveMode::LineLoops),
            "line loops",
            mode_glb(Mode::LineLoop),
        ),
        (
            UnsupportedFeature::PrimitiveMode(PrimitiveMode::LineStrips),
            "line strips",
            mode_glb(Mode::LineStrip),
        ),
        (
            UnsupportedFeature::PrimitiveMode(PrimitiveMode::TriangleStrips),
            "triangle strips",
            mode_glb(Mode::TriangleStrip),
        ),
        (
            UnsupportedFeature::PrimitiveMode(PrimitiveMode::TriangleFans),
            "triangle fans",
            mode_glb(Mode::TriangleFan),
        ),
        (
            UnsupportedFeature::ZeroScale,
            "zero scale",
            zero_scale_glb(),
        ),
        (
            UnsupportedFeature::SecondUvSet,
            "second UV set",
            second_uv_glb(),
        ),
        (
            UnsupportedFeature::NormalMapWithoutUvs,
            "normal map without UV set 0",
            normal_map_glb(None),
        ),
        (
            UnsupportedFeature::TextureTransform,
            "KHR_texture_transform",
            texture_transform_glb(),
        ),
    ];
    let (vfs, io) = writable_vfs();

    for (index, (expected, feature, data)) in cases.into_iter().enumerate() {
        let path = save(&vfs, &io, &format!("/models/case{index}.glb"), data);
        match try_import(&vfs, &io, &path, &GeometryImportSettings::default()) {
            Err(AssetImportError::UnsupportedFeature(rejection)) => {
                let text = rejection.to_string();
                assert_eq!(rejection, expected);
                assert!(text.contains(feature), "{text:?} does not name {feature:?}");
            }
            other => panic!("{feature:?} imported as {other:?}"),
        }
    }
    assert_eq!(payload_count(&vfs, &io), 0);
}

#[test]
fn normal_mapped_triangle_with_uvs_is_accepted() {
    let (vfs, io) = writable_vfs();
    let path = save(&vfs, &io, "/models/normal.glb", normal_map_glb(Some(&UVS)));

    let content = import_content(&vfs, &io, &path).unwrap();

    assert_eq!(content.models.len(), 1);
}

#[test]
fn converts_to_z_up() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let node = triangle_scene(
        &mut fixture,
        PrimitiveData {
            positions: &TRIANGLE,
            normals: Some(&NORMALS),
            uvs: Some(&UVS),
            indices: Some(&[0, 1, 2]),
            ..Default::default()
        },
    );
    fixture.translate(node, [0.0, 1.0, 0.0]);
    let path = save(&vfs, &io, "/models/up.glb", fixture.glb());

    let content = import_content(&vfs, &io, &path).unwrap();
    let model = &content.models[0];
    let primitive = &model.meshes[0].details[0].primitives.as_ref().unwrap()[0];
    let vertices = &primitive.vertices;
    let positions = [
        vertices[0].position,
        vertices[1].position,
        vertices[2].position,
    ];

    assert_eq!(vertices[0].position, [0.0, 0.0, 1.0]);
    assert_eq!(vertices[0].normal, [0.0, 0.0, 1.0]);
    assert_eq!(primitive.indices, vec![0, 1, 2]);
    assert_close(
        &triangle_normal(positions),
        &z_up(triangle_normal(TRIANGLE)),
    );
    assert_close(
        &triangle_tangent(positions, UVS),
        &z_up(triangle_tangent(TRIANGLE, UVS)),
    );

    let transform = &model.nodes[0].transform;
    assert_eq!(transform.translate, [0.0, 0.0, 1.0]);
    assert_eq!(transform.rotate, [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(transform.scale, [1.0, 1.0, 1.0]);

    let asset = import_and_load(&vfs, &io, &path, &GeometryImportSettings::default());
    let lod = detail_lod(&asset, 0);
    let tolerance = lod.position_scale / 32767.0;
    let stored = stored_vertices(&asset, 0);
    assert_eq!(stored.len(), 3);
    for (position, _) in stored {
        assert!(
            position_matches(position, &[TRIANGLE.map(z_up)], tolerance),
            "{position:?} is not a converted source position"
        );
    }
    let triangles = stripped_triangles(&asset);
    assert_eq!(triangles.len(), 1);
    let winding = dot(
        triangle_normal(triangles[0]),
        z_up(triangle_normal(TRIANGLE)),
    );
    assert!(winding > 0.99, "the triangle winding changed to {winding}");
    assert_eq!(
        asset.models[0].transformations[0].translate,
        [0.0, 0.0, 1.0]
    );
}

#[test]
fn a_sheared_node_matrix_is_decomposed() {
    let (vfs, io) = writable_vfs();
    let path = save(
        &vfs,
        &io,
        "/models/shear.glb",
        matrix_glb([
            1.0, 0.0, 0.0, 0.0, 0.5, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ]),
    );

    let content = import_content(&vfs, &io, &path).unwrap();
    let transform = content.models[0].nodes[0].transform;

    assert_eq!(transform.translate, [0.0; 3]);
    assert_close(&transform.scale, &[1.0, 1.0, 1.25f32.sqrt()]);
    assert_ne!(transform.rotate, [0.0, 0.0, 0.0, 1.0]);
}

#[test]
fn converts_a_node_matrix_to_z_up() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let group = fixture.node("group");
    let decomposed = fixture.node("decomposed");
    fixture.translate(decomposed, [0.0, 1.0, 0.0]);
    fixture.rotate(decomposed, [0.0, 0.0, FRAC_1_SQRT_2, FRAC_1_SQRT_2]);
    fixture.scale(decomposed, [2.0, 3.0, 4.0]);
    let matrix = fixture.node("matrix");
    fixture.matrix(
        matrix,
        [
            0.0, 2.0, 0.0, 0.0, -3.0, 0.0, 0.0, 0.0, 0.0, 0.0, 4.0, 0.0, 0.0, 1.0, 0.0, 1.0,
        ],
    );
    fixture.children(group, &[decomposed, matrix]);
    fixture.scene(&[group]);
    let path = save(&vfs, &io, "/models/node.glb", fixture.glb());

    let content = import_content(&vfs, &io, &path).unwrap();
    let model = &content.models[0];

    for transform in [&model.nodes[1].transform, &model.nodes[2].transform] {
        assert_close(&transform.translate, &[0.0, 0.0, 1.0]);
        assert_close(
            &canonical(transform.rotate),
            &canonical([0.0, -FRAC_1_SQRT_2, 0.0, FRAC_1_SQRT_2]),
        );
        assert_close(&transform.scale, &[2.0, 4.0, 3.0]);
    }
}

#[test]
fn detail_thresholds_are_descending() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let mesh = fixture.triangle_mesh();
    let low = fixture.mesh_node("a", mesh);
    let high = fixture.mesh_node("a-50", mesh);
    let group = fixture.node("group");
    fixture.children(group, &[low, high]);
    fixture.scene(&[group]);
    let path = save(&vfs, &io, "/models/detail.glb", fixture.glb());

    let content = import_content(&vfs, &io, &path).unwrap();
    let model = &content.models[0];
    let details = &model.meshes[0].details;

    assert_eq!(
        details
            .iter()
            .map(|detail| detail.threshold.get())
            .collect::<Vec<_>>(),
        vec![50, 0]
    );
    assert!(details.iter().all(|detail| detail.primitives.is_some()));
    assert_eq!(model.meshes.len(), 1);
    assert_eq!(model.meshes[0].name, "a");
    assert_eq!(model.nodes.len(), 2);
    assert_eq!(model.nodes[1].name, "a");
    assert_eq!(model.node_meshes, vec![(1, 0)]);

    let asset = import_and_load(&vfs, &io, &path, &GeometryImportSettings::default());

    assert_eq!(
        asset
            .details
            .iter()
            .map(|detail| detail.threshold)
            .collect::<Vec<_>>(),
        vec![50, 0]
    );
    assert_eq!(asset.meshes.len(), 1);
    assert_eq!(asset.meshes[0].first_detail, 0);
    assert_eq!(asset.meshes[0].detail_count, 2);
    assert!(asset.details.iter().all(|detail| detail.lod.is_some()));
    assert_eq!(asset.mesh_names, vec!["a"]);
}

#[test]
fn a_duplicate_detail_threshold_fails() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let mesh = fixture.triangle_mesh();
    let first = fixture.mesh_node("a-50", mesh);
    let second = fixture.mesh_node("a-50", mesh);
    let group = fixture.node("group");
    fixture.children(group, &[first, second]);
    fixture.scene(&[group]);
    let path = save(&vfs, &io, "/models/duplicate-threshold.glb", fixture.glb());

    let error = import_content(&vfs, &io, &path).unwrap_err();

    match error {
        AssetImportError::Geometry(rejection) => assert_eq!(
            rejection,
            Rejection::DuplicateDetailThreshold {
                mesh: String::from("a"),
                threshold: 50,
            }
        ),
        other => panic!("imported as {other:?}"),
    }
}

#[test]
fn a_name_without_a_detail_suffix_has_threshold_zero() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let mesh = fixture.triangle_mesh();
    let node = fixture.mesh_node("wall", mesh);
    fixture.scene(&[node]);
    let path = save(&vfs, &io, "/models/suffix.glb", fixture.glb());

    let content = import_content(&vfs, &io, &path).unwrap();
    let model = &content.models[0];

    assert_eq!(model.nodes[0].name, "wall");
    assert_eq!(model.meshes[0].details.len(), 1);
    assert_eq!(model.meshes[0].details[0].threshold.get(), 0);
}

#[test]
fn a_suffix_outside_the_threshold_range_is_a_normal_name() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let mesh = fixture.triangle_mesh();
    let node = fixture.mesh_node("wall-101", mesh);
    fixture.scene(&[node]);
    let path = save(&vfs, &io, "/models/out-of-range.glb", fixture.glb());

    let content = import_content(&vfs, &io, &path).unwrap();
    let model = &content.models[0];

    assert_eq!(model.nodes[0].name, "wall-101");
    assert_eq!(model.meshes[0].details.len(), 1);
    assert_eq!(model.meshes[0].details[0].threshold.get(), 0);
}

#[test]
fn an_empty_detail_level_is_allowed_only_last() {
    let (vfs, io) = writable_vfs();
    let mut accepted = Fixture::new();
    let mesh = accepted.triangle_mesh();
    let empty = accepted.mesh("empty", Vec::new());
    let high = accepted.mesh_node("a-50", mesh);
    let low = accepted.mesh_node("a", empty);
    let group = accepted.node("group");
    accepted.children(group, &[high, low]);
    accepted.scene(&[group]);
    let path = save(&vfs, &io, "/models/empty-last.glb", accepted.glb());

    let content = import_content(&vfs, &io, &path).unwrap();
    let details = &content.models[0].meshes[0].details;

    assert_eq!(details[0].threshold.get(), 50);
    assert!(details[0].primitives.is_some());
    assert_eq!(details[1].threshold.get(), 0);
    assert!(details[1].primitives.is_none());

    let mut rejected = Fixture::new();
    let mesh = rejected.triangle_mesh();
    let empty = rejected.mesh("empty", Vec::new());
    let low = rejected.mesh_node("a", mesh);
    let high = rejected.mesh_node("a-50", empty);
    let group = rejected.node("group");
    rejected.children(group, &[low, high]);
    rejected.scene(&[group]);
    let path = save(&vfs, &io, "/models/empty-first.glb", rejected.glb());

    let error = import_content(&vfs, &io, &path).unwrap_err();

    match error {
        AssetImportError::Geometry(rejection) => assert_eq!(
            rejection,
            Rejection::EmptyDetailLevel {
                mesh: String::from("a"),
                threshold: 50,
            }
        ),
        other => panic!("imported as {other:?}"),
    }
}

#[test]
fn a_level_without_triangles_is_allowed_only_last() {
    let asset = processed(single_mesh_content(
        "mesh",
        vec![
            (50, vec![source_primitive(&TRIANGLE, &[0, 1, 2], 0)]),
            (0, vec![source_primitive(&TRIANGLE, &[], 0)]),
        ],
        vec![default_material()],
    ));

    assert!(asset.details[0].lod.is_some());
    assert!(asset.details[1].lod.is_none());
    assert_eq!(asset.details[1].threshold, 0);

    let error = LegacyProcessor::new(GeometryImportSettings::default())
        .process(single_mesh_content(
            "mesh",
            vec![
                (50, vec![source_primitive(&TRIANGLE, &[], 0)]),
                (0, vec![source_primitive(&TRIANGLE, &[0, 1, 2], 0)]),
            ],
            vec![default_material()],
        ))
        .unwrap_err();

    match error {
        AssetPipelineError::Geometry(rejection) => assert_eq!(
            rejection,
            Rejection::EmptyDetailLevel {
                mesh: String::from("mesh"),
                threshold: 50,
            }
        ),
        other => panic!("packed as {other:?}"),
    }
}

#[test]
fn one_mesh_two_nodes() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let mesh = fixture.triangle_mesh();
    let first = fixture.mesh_node("wall", mesh);
    let second = fixture.mesh_node("wall_front", mesh);
    fixture.translate(second, [10.0, 0.0, 0.0]);
    let group = fixture.node("group");
    fixture.children(group, &[first, second]);
    fixture.scene(&[group]);
    let path = save(&vfs, &io, "/models/shared.glb", fixture.glb());

    let content = import_content(&vfs, &io, &path).unwrap();
    let model = &content.models[0];

    assert_eq!(model.meshes.len(), 1);
    assert_eq!(model.meshes[0].name, "wall");
    assert_eq!(model.node_meshes, vec![(1, 0), (2, 0)]);
    assert_eq!(model.nodes[2].transform.translate, [10.0, 0.0, 0.0]);
    assert_eq!(model.nodes[1].transform.translate, [0.0, 0.0, 0.0]);

    let primitives = model.meshes[0].details[0].primitives.as_ref().unwrap();
    let positions = primitives[0]
        .vertices
        .iter()
        .map(|vertex| vertex.position)
        .collect::<Vec<_>>();
    let expected = TRIANGLE.map(z_up);
    for (position, expected) in positions.iter().zip(expected) {
        assert_eq!(*position, expected);
    }

    let asset = import_and_load(&vfs, &io, &path, &GeometryImportSettings::default());
    let lod = detail_lod(&asset, 0);
    let tolerance = lod.position_scale / 32767.0;
    assert_eq!(asset.meshes.len(), 1);
    assert_eq!(asset.mesh_names, vec!["wall"]);
    assert_eq!(asset.models[0].node_meshes, vec![(1, 0), (2, 0)]);
    assert_eq!(
        asset.models[0].transformations[2].translate,
        [10.0, 0.0, 0.0]
    );
    assert_eq!(
        asset.models[0].transformations[1].translate,
        [0.0, 0.0, 0.0]
    );
    let stored = stored_vertices(&asset, 0);
    assert_eq!(stored.len(), 3);
    for (position, _) in stored {
        assert!(
            position_matches(position, &[expected], tolerance),
            "{position:?} is not a converted source position"
        );
    }
}

#[test]
fn two_equal_chains_share_one_mesh() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let mesh = fixture.triangle_mesh();
    let first = fixture.mesh_node("wall", mesh);
    let copy = fixture.mesh_node("wall_copy", mesh);
    let group = fixture.node("group");
    fixture.children(group, &[first, copy]);
    fixture.scene(&[group]);
    let path = save(&vfs, &io, "/models/chain.glb", fixture.glb());

    let content = import_content(&vfs, &io, &path).unwrap();
    let model = &content.models[0];

    assert_eq!(model.meshes.len(), 1);
    assert_eq!(model.meshes[0].name, "wall");
    assert_eq!(model.node_meshes, vec![(1, 0), (2, 0)]);
    assert_eq!(model.nodes[2].name, "wall_copy");
}

#[test]
fn mesh_names_are_unique_per_model() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let left_mesh = fixture.triangle_mesh();
    let right_mesh = fixture.triangle_mesh();
    let left = fixture.mesh_node("wall", left_mesh);
    let right = fixture.mesh_node("wall", right_mesh);
    let left_group = fixture.node("left");
    fixture.children(left_group, &[left]);
    let right_group = fixture.node("right");
    fixture.children(right_group, &[right]);
    let root = fixture.node("root");
    fixture.children(root, &[left_group, right_group]);
    fixture.scene(&[root]);
    let path = save(&vfs, &io, "/models/mesh-name.glb", fixture.glb());

    let error = import_content(&vfs, &io, &path).unwrap_err();

    match error {
        AssetImportError::Geometry(rejection) => assert_eq!(
            rejection,
            Rejection::DuplicateMeshName {
                mesh: String::from("wall"),
            }
        ),
        other => panic!("imported as {other:?}"),
    }
    assert_eq!(payload_count(&vfs, &io), 0);
}

#[test]
fn repeated_mesh_names_across_models_are_accepted() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let mesh = fixture.triangle_mesh();
    let left_wall = fixture.mesh_node("wall", mesh);
    let first_group = fixture.node("group");
    let second_group = fixture.node("group");
    let left = fixture.node("A");
    fixture.children(left, &[left_wall, first_group, second_group]);
    let right_wall = fixture.mesh_node("wall", mesh);
    let right = fixture.node("B");
    fixture.children(right, &[right_wall]);
    fixture.scene(&[left, right]);
    let path = save(&vfs, &io, "/models/repeated.glb", fixture.glb());

    let content = import_content(&vfs, &io, &path).unwrap();

    assert_eq!(content.models.len(), 2);
    assert_eq!(content.models[0].meshes[0].name, "wall");
    assert_eq!(content.models[1].meshes[0].name, "wall");
    assert_eq!(content.models[0].nodes[2].name, "group");
    assert_eq!(content.models[0].nodes[3].name, "group");

    let asset = processed(content);
    assert_eq!(asset.model_names, vec!["A", "B"]);
    assert_eq!(asset.mesh_names, vec!["wall", "wall"]);
    assert_eq!(asset.meshes.len(), 2);
    assert_eq!(asset.meshes[0].name_index, 0);
    assert_eq!(asset.meshes[1].name_index, 1);
    assert_eq!(
        (asset.models[0].first_mesh, asset.models[0].mesh_count),
        (0, 1)
    );
    assert_eq!(
        (asset.models[1].first_mesh, asset.models[1].mesh_count),
        (1, 1)
    );
    assert_eq!(
        asset.models[0].node_names,
        vec!["A", "wall", "group", "group"]
    );

    let asset = round_trip(&vfs, &io, &path, &GeometryImportSettings::default(), asset);
    assert_eq!(asset.model_names, vec!["A", "B"]);
    assert_eq!(asset.mesh_names, vec!["wall", "wall"]);
    assert_eq!(asset.meshes.len(), 2);
    assert_eq!(asset.meshes[0].name_index, 0);
    assert_eq!(asset.meshes[1].name_index, 1);
    assert_eq!(
        (asset.models[0].first_mesh, asset.models[0].mesh_count),
        (0, 1)
    );
    assert_eq!(
        (asset.models[1].first_mesh, asset.models[1].mesh_count),
        (1, 1)
    );

    let mut shared = default_material();
    shared.name = String::from("shared");
    let mut other = second_material();
    other.name = String::from("shared");
    let asset = processed(one_detail_content(
        vec![
            source_primitive(&PLANE_QUAD, &PLANE_QUAD_INDICES, 0),
            source_primitive(&TRIANGLE, &[0, 1, 2], 1),
        ],
        vec![shared, other],
    ));
    assert_eq!(asset.materials.len(), 2);
    assert_eq!(
        asset.material_names,
        vec![String::from("shared"), String::from("shared")]
    );
}

#[test]
fn a_folded_detail_object_must_share_the_transform() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let mesh = fixture.triangle_mesh();
    let low = fixture.mesh_node("a", mesh);
    let high = fixture.mesh_node("a-50", mesh);
    fixture.translate(high, [0.0, 1.0, 0.0]);
    let group = fixture.node("group");
    fixture.children(group, &[low, high]);
    fixture.scene(&[group]);
    let path = save(&vfs, &io, "/models/folded-transform.glb", fixture.glb());

    let error = import_content(&vfs, &io, &path).unwrap_err();

    match error {
        AssetImportError::Geometry(rejection) => assert_eq!(
            rejection,
            Rejection::DetailTransformMismatch {
                object: String::from("a"),
                mesh: String::from("a"),
            }
        ),
        other => panic!("imported as {other:?}"),
    }
}

#[test]
fn a_folded_detail_object_must_have_no_children() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let mesh = fixture.triangle_mesh();
    let low = fixture.mesh_node("a", mesh);
    let child = fixture.node("child");
    fixture.children(low, &[child]);
    let high = fixture.mesh_node("a-50", mesh);
    let group = fixture.node("group");
    fixture.children(group, &[low, high]);
    fixture.scene(&[group]);
    let path = save(&vfs, &io, "/models/folded-children.glb", fixture.glb());

    let error = import_content(&vfs, &io, &path).unwrap_err();

    match error {
        AssetImportError::Geometry(rejection) => assert_eq!(
            rejection,
            Rejection::DetailHasChildren {
                object: String::from("a"),
            }
        ),
        other => panic!("imported as {other:?}"),
    }
}

#[test]
fn authored_levels_only() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let mesh = fixture.triangle_mesh();
    let node = fixture.mesh_node("wall", mesh);
    fixture.scene(&[node]);
    let path = save(&vfs, &io, "/models/authored.glb", fixture.glb());

    let content = import_content(&vfs, &io, &path).unwrap();
    let details = &content.models[0].meshes[0].details;

    assert_eq!(details.len(), 1);
    assert_eq!(details[0].threshold.get(), 0);
    assert!(details[0].primitives.is_some());
}

#[test]
fn unnamed_roots_are_numbered() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let mesh = fixture.triangle_mesh();
    let first = fixture.mesh_node("first", mesh);
    let second = fixture.mesh_node("second", mesh);
    fixture.root.nodes[first.value()].name = None;
    fixture.root.nodes[second.value()].name = None;
    fixture.scene(&[first, second]);
    let path = save(&vfs, &io, "/models/numbered.glb", fixture.glb());

    let content = import_content(&vfs, &io, &path).unwrap();

    assert_eq!(content.models[0].name, "numbered_0");
    assert_eq!(content.models[1].name, "numbered_1");
}

const MIXED_NORMALS: [[f32; 3]; 3] = [[0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]];
const TWO_TRIANGLES: [[f32; 3]; 5] = [
    [0.0, 0.0, 0.0],
    [0.0, 0.0, 2.0],
    [2.0, 0.0, 0.0],
    [0.0, 1.0, 0.0],
    [1.0, 1.0, 0.0],
];

fn painted_material(fixture: &mut Fixture) -> Index<json::Material> {
    let image = fixture.image("albedo", "albedo.png");
    let texture = fixture.texture(image);
    fixture.material(json::Material {
        name: Some(String::from("painted")),
        pbr_metallic_roughness: json::material::PbrMetallicRoughness {
            base_color_factor: json::material::PbrBaseColorFactor([0.25, 0.5, 0.75, 1.0]),
            base_color_texture: Some(json::texture::Info {
                index: texture,
                tex_coord: 0,
                extensions: None,
                extras: Default::default(),
            }),
            metallic_factor: json::material::StrengthFactor(0.25),
            roughness_factor: json::material::StrengthFactor(0.5),
            metallic_roughness_texture: None,
            extensions: None,
            extras: Default::default(),
        },
        emissive_factor: json::material::EmissiveFactor([0.1, 0.2, 0.3]),
        emissive_texture: None,
        normal_texture: None,
        occlusion_texture: None,
        extensions: Some(json::extensions::material::Material {
            emissive_strength: Some(json::extensions::material::EmissiveStrength {
                emissive_strength: json::extensions::material::EmissiveStrengthFactor(2.5),
            }),
            ..Default::default()
        }),
        ..Default::default()
    })
}

fn shared_material(fixture: &mut Fixture) -> Index<json::Material> {
    fixture.material(json::Material {
        name: Some(String::from("shared")),
        pbr_metallic_roughness: json::material::PbrMetallicRoughness {
            base_color_factor: json::material::PbrBaseColorFactor([0.5, 0.5, 0.5, 1.0]),
            ..Default::default()
        },
        ..Default::default()
    })
}

fn triangle_primitive<'a>(data: PrimitiveData<'a>) -> PrimitiveData<'a> {
    PrimitiveData {
        positions: &TRIANGLE,
        normals: Some(&NORMALS),
        indices: Some(&[0, 1, 2]),
        ..data
    }
}

#[test]
fn material_fields_round_trip() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let material = painted_material(&mut fixture);
    let painted = fixture.primitive(PrimitiveData {
        uvs: Some(&UVS),
        material: Some(material),
        ..triangle_primitive(PrimitiveData::default())
    });
    let painted_mesh = fixture.mesh("painted", vec![painted]);
    let painted_node = fixture.mesh_node("painted", painted_mesh);
    let plain_mesh = fixture.triangle_mesh();
    let plain_node = fixture.mesh_node("plain", plain_mesh);
    fixture.scene(&[painted_node, plain_node]);
    let path = save(&vfs, &io, "/models/material.glb", fixture.glb());

    let content = import_content(&vfs, &io, &path).unwrap();

    let expected = MaterialContent {
        name: String::from("painted"),
        base_color: [0.25, 0.5, 0.75, 1.0],
        metallic: 0.25,
        roughness: 0.5,
        emissive_color: [0.1, 0.2, 0.3],
        emissive_power: 2.5,
        base_color_map: Some(map_id(&path, 0, ImageAssetPurpose::Texture)),
        metallic_roughness_map: None,
        normal_map: None,
        occlusion_map: None,
        emissive_map: None,
    };
    assert_eq!(
        content.materials,
        vec![
            expected,
            default_material_named("material_material_default")
        ]
    );

    let painted = first_primitive(&content, 0).material;
    let plain = first_primitive(&content, 1).material;
    assert_eq!((painted, plain), (0, 1));

    let map = content.materials[0].base_color_map.as_ref().unwrap();
    assert_eq!(map.purpose(), ImageAssetPurpose::Texture);
    assert!(map.need_mips());
    assert!(!map.need_compression());

    let source = content.materials[0].clone();
    let default_name = content.materials[1].name.clone();
    let asset = processed(content);
    assert_eq!(asset.materials.len(), 2);
    assert_eq!(
        asset.material_names,
        vec![source.name.clone(), default_name]
    );
    let painted_asset = &asset.materials[0];
    assert_eq!(painted_asset.base_color, source.base_color);
    assert_eq!(painted_asset.metallic, source.metallic);
    assert_eq!(painted_asset.roughness, source.roughness);
    assert_eq!(painted_asset.emissive_color, source.emissive_color);
    assert_eq!(painted_asset.emissive_power, source.emissive_power);
    assert_eq!(painted_asset.base_color_map, source.base_color_map);
    assert_eq!(
        painted_asset.metallic_roughness_map,
        source.metallic_roughness_map
    );
    assert_eq!(painted_asset.normal_map, source.normal_map);
    assert_eq!(painted_asset.occlusion_map, source.occlusion_map);
    assert_eq!(painted_asset.emissive_map, source.emissive_map);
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
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let first = shared_material(&mut fixture);
    let second = shared_material(&mut fixture);
    let left = fixture.primitive(PrimitiveData {
        material: Some(first),
        ..triangle_primitive(PrimitiveData::default())
    });
    let right = fixture.primitive(PrimitiveData {
        material: Some(second),
        ..triangle_primitive(PrimitiveData::default())
    });
    let pair = fixture.mesh("pair", vec![left, right]);
    let pair_node = fixture.mesh_node("pair", pair);
    let single = fixture.primitive(PrimitiveData {
        material: Some(second),
        ..triangle_primitive(PrimitiveData::default())
    });
    let single_mesh = fixture.mesh("single", vec![single]);
    let single_node = fixture.mesh_node("single", single_mesh);
    fixture.scene(&[pair_node, single_node]);
    let path = save(&vfs, &io, "/models/deduplicated.glb", fixture.glb());

    let content = import_content(&vfs, &io, &path).unwrap();

    assert_eq!(content.materials.len(), 2);
    assert_eq!(content.materials[0].name, "shared");
    assert_eq!(content.materials[1].name, "shared");
    let mut referenced = Vec::new();
    for model in &content.models {
        for mesh in &model.meshes {
            for primitive in mesh.details[0].primitives.as_ref().unwrap() {
                referenced.push(primitive.material);
            }
        }
    }
    assert_eq!(referenced, vec![0, 1, 1]);

    let asset = processed(content);
    assert_eq!(asset.materials.len(), 2);
    assert_eq!(
        asset.material_names,
        vec![String::from("shared"), String::from("shared")]
    );
    let mut materials = asset
        .meshlets
        .iter()
        .map(|meshlet| meshlet.material_index)
        .collect::<Vec<_>>();
    materials.sort_unstable();
    materials.dedup();
    assert_eq!(materials, vec![0, 1]);

    let mut first = default_material();
    first.name = String::from("first");
    let mut second = first.clone();
    second.name = String::from("second");
    let same = first.clone();
    let asset = processed(one_detail_content(
        vec![
            source_primitive(&PLANE_QUAD, &PLANE_QUAD_INDICES, 0),
            source_primitive(&TRIANGLE, &[0, 1, 2], 1),
            source_primitive(&TRIANGLE, &[0, 1, 2], 2),
        ],
        vec![first, second, same],
    ));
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

    let asset = processed(one_detail_content(
        vec![
            source_primitive(&PLANE_QUAD, &PLANE_QUAD_INDICES, 0),
            source_primitive(&TRIANGLE, &[0, 1, 2], 1),
        ],
        vec![default_material(), second_material()],
    ));
    assert_eq!(asset.materials.len(), 2);
    let ordered = asset
        .meshlets
        .iter()
        .map(|meshlet| meshlet.material_index)
        .collect::<Vec<_>>();
    assert_eq!(ordered.len(), 2);
    assert!(
        ordered.windows(2).all(|pair| pair[0] <= pair[1]),
        "a detail level mixes materials: {ordered:?}"
    );
    let mut materials = ordered;
    materials.dedup();
    assert_eq!(materials, vec![0, 1]);

    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let used = shared_material(&mut fixture);
    let _unused = fixture.material(json::Material {
        name: Some(String::from("unused")),
        ..Default::default()
    });
    let primitive = fixture.primitive(PrimitiveData {
        material: Some(used),
        ..triangle_primitive(PrimitiveData::default())
    });
    let mesh = fixture.mesh("wall", vec![primitive]);
    let node = fixture.mesh_node("wall", mesh);
    fixture.scene(&[node]);
    let path = save(&vfs, &io, "/models/unused-material.glb", fixture.glb());

    let content = import_content(&vfs, &io, &path).unwrap();
    assert_eq!(content.materials.len(), 2);
    assert_eq!(content.materials[0].name, "shared");
    assert_eq!(content.materials[1].name, "unused");
    assert_eq!(first_primitive(&content, 0).material, 0);

    let asset = processed(content);
    assert_eq!(asset.materials.len(), 2);
    assert_eq!(
        asset.material_names,
        vec![String::from("shared"), String::from("unused")]
    );
}

#[test]
fn a_missing_image_keeps_the_identifier() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let image = fixture.image("missing", "missing.png");
    let texture = fixture.texture(image);
    let material = fixture.material(json::Material {
        name: Some(String::from("textured")),
        pbr_metallic_roughness: json::material::PbrMetallicRoughness {
            base_color_texture: Some(json::texture::Info {
                index: texture,
                tex_coord: 0,
                extensions: None,
                extras: Default::default(),
            }),
            ..Default::default()
        },
        ..Default::default()
    });
    let textured = fixture.primitive(PrimitiveData {
        uvs: Some(&UVS),
        material: Some(material),
        ..triangle_primitive(PrimitiveData::default())
    });
    let plain = fixture.primitive(triangle_primitive(PrimitiveData::default()));
    let mesh = fixture.mesh("wall", vec![textured, plain]);
    let node = fixture.mesh_node("wall", mesh);
    fixture.scene(&[node]);
    let path = save(&vfs, &io, "/models/missing-image.glb", fixture.glb());

    let content = import_content(&vfs, &io, &path).unwrap();

    assert_eq!(content.materials.len(), 2);
    assert_eq!(
        content.materials[0].base_color_map,
        Some(map_id(&path, 0, ImageAssetPurpose::Texture))
    );
    assert_eq!(
        content.materials[1],
        default_material_named("missing-image_material_default")
    );
    let primitives = first_detail(&content, 0);
    assert_eq!(primitives[0].material, 0);
    assert_eq!(primitives[1].material, 1);
}

#[test]
fn source_uvs_and_normals_are_read_in_z_up() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let explicit = fixture.primitive(PrimitiveData {
        normals: Some(&MIXED_NORMALS),
        uvs: Some(&UVS),
        ..triangle_primitive(PrimitiveData::default())
    });
    let implicit = fixture.primitive(PrimitiveData {
        positions: &TRIANGLE,
        normals: Some(&MIXED_NORMALS),
        uvs: Some(&UVS),
        indices: None,
        ..PrimitiveData::default()
    });
    let mesh = fixture.mesh("attributes", vec![explicit, implicit]);
    let node = fixture.mesh_node("attributes", mesh);
    fixture.scene(&[node]);
    let path = save(&vfs, &io, "/models/attributes.glb", fixture.glb());

    let content = import_content(&vfs, &io, &path).unwrap();
    let primitives = first_detail(&content, 0);

    assert_eq!(primitives[1].indices, vec![0, 1, 2]);
    for primitive in primitives {
        assert_eq!(primitive.indices, vec![0, 1, 2]);
        let positions = [0, 1, 2].map(|index| primitive.vertices[index].position);
        for index in 0..3 {
            let vertex = &primitive.vertices[index];
            assert_eq!(vertex.uv, UVS[index]);
            assert_close(&vertex.normal, &z_up(MIXED_NORMALS[index]));
            assert!((length(vertex.normal) - 1.0).abs() <= 1e-5);
        }
        assert_close(
            &triangle_tangent(positions, UVS),
            &z_up(triangle_tangent(TRIANGLE, UVS)),
        );
    }
}

#[test]
fn missing_normals_are_generated() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let primitive = fixture.primitive(PrimitiveData {
        positions: &TWO_TRIANGLES,
        indices: Some(&[0, 1, 2, 0, 3, 4]),
        ..PrimitiveData::default()
    });
    let mesh = fixture.mesh("generated", vec![primitive]);
    let node = fixture.mesh_node("generated", mesh);
    fixture.scene(&[node]);
    let path = save(&vfs, &io, "/models/generated.glb", fixture.glb());

    let content = import_content(&vfs, &io, &path).unwrap();
    let vertices = &first_detail(&content, 0)[0].vertices;

    assert_eq!(vertices.len(), 5);
    assert_close(&vertices[0].normal, &z_up(normalized([0.0, 4.0, -1.0])));
    for vertex in &vertices[1..3] {
        assert_close(&vertex.normal, &z_up([0.0, 1.0, 0.0]));
    }
    for vertex in &vertices[3..] {
        assert_close(&vertex.normal, &z_up([0.0, 0.0, -1.0]));
    }
    for vertex in vertices {
        assert!((length(vertex.normal) - 1.0).abs() <= 1e-5);
    }
}

#[test]
fn an_invalid_index_buffer_fails() {
    let (vfs, io) = writable_vfs();

    let cases = [
        (
            &[0u32, 1, 3][..],
            Rejection::IndexOutOfRange {
                index: 3,
                vertices: 3,
            },
        ),
        (
            &[0u32, 1][..],
            Rejection::IndexCountNotTriangles { count: 2 },
        ),
    ];
    for (index, (indices, expected)) in cases.into_iter().enumerate() {
        let mut fixture = Fixture::new();
        let primitive = fixture.primitive(PrimitiveData {
            indices: Some(indices),
            ..triangle_primitive(PrimitiveData::default())
        });
        let mesh = fixture.mesh("invalid", vec![primitive]);
        let node = fixture.mesh_node("invalid", mesh);
        fixture.scene(&[node]);
        let path = save(
            &vfs,
            &io,
            &format!("/models/index{index}.glb"),
            fixture.glb(),
        );

        match import_content(&vfs, &io, &path) {
            Err(AssetImportError::Geometry(rejection)) => assert_eq!(rejection, expected),
            other => panic!("{indices:?} imported as {other:?}"),
        }
    }
}

const HULL_NEAR: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
const HULL_FAR: [[f32; 3]; 3] = [[2.0, 0.0, 0.0], [3.0, 0.0, 0.0], [2.0, 0.0, 1.0]];

struct HullSource<'a> {
    name: &'a str,
    positions: &'a [[f32; 3]],
    indices: &'a [u32],
}

fn hull_source<'a>(name: &'a str, positions: &'a [[f32; 3]]) -> HullSource<'a> {
    HullSource {
        name,
        positions,
        indices: &[0, 1, 2],
    }
}

fn wall_with(hulls: &[HullSource<'_>]) -> Vec<u8> {
    let mut fixture = Fixture::new();
    let mesh = fixture.triangle_mesh();
    let wall = fixture.mesh_node("wall", mesh);
    let mut children = vec![wall];
    for hull in hulls {
        let primitive = fixture.primitive(PrimitiveData {
            positions: hull.positions,
            indices: Some(hull.indices),
            ..Default::default()
        });
        let mesh = fixture.mesh(hull.name, vec![primitive]);
        children.push(fixture.mesh_node(hull.name, mesh));
    }
    let group = fixture.node("group");
    fixture.children(group, &children);
    fixture.scene(&[group]);
    fixture.glb()
}

#[test]
fn one_collision_object_shared_by_two_nodes_is_one_group() {
    let mut fixture = Fixture::new();
    let mesh = fixture.triangle_mesh();
    let wall = fixture.mesh_node("wall", mesh);
    let primitive = fixture.primitive(PrimitiveData {
        positions: &CUBE,
        indices: Some(&CUBE_INDICES),
        ..Default::default()
    });
    let hull = fixture.mesh("COL-wall", vec![primitive]);
    let first = fixture.mesh_node("COL-wall-a", hull);
    let second = fixture.mesh_node("COL-wall-b", hull);
    fixture.matrix(
        second,
        [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 10.0, 0.0, 0.0, 1.0,
        ],
    );
    let group = fixture.node("group");
    fixture.children(group, &[wall, first, second]);
    fixture.scene(&[group]);
    let (vfs, io) = writable_vfs();
    let path = save(&vfs, &io, "/models/col-shared.glb", fixture.glb());

    let content = import_content(&vfs, &io, &path).unwrap();
    assert_eq!(content.models[0].colliders.len(), 1);
    assert_eq!(content.models[0].node_colliders, vec![(2, 0), (3, 0)]);
    assert_eq!(content.models[0].colliders[0].hulls.len(), 1);
    assert_eq!(
        content.models[0].colliders[0].hulls[0].vertices,
        CUBE.map(z_up).to_vec(),
        "a node transform leaked into the hull of the shared collision object"
    );

    let asset = processed(content);
    assert_eq!(asset.collision_groups.len(), 1);
    assert_eq!(asset.collision_groups[0].collision_mesh_count, 1);
    assert_eq!(asset.collision_meshes.len(), 1);
    assert_eq!(asset.models[0].node_colliders, vec![(2, 0), (3, 0)]);
    let hull = asset.collision_meshes[0];
    let stored = hull_positions(&asset, hull);
    for corner in CUBE.map(z_up) {
        assert!(
            stored
                .iter()
                .any(|position| distance(*position, corner) < 1e-5),
            "the stored hull is missing the source corner {corner:?}"
        );
    }
}

fn collider_of(
    content: &GeometryContent,
    index: usize,
) -> &assets_pipeline::content::ColliderContent {
    &content.models[0].colliders[index]
}

#[test]
fn collision_names() {
    let (vfs, io) = writable_vfs();

    let single = wall_with(&[hull_source("COL-wall", &HULL_NEAR)]);
    let path = save(&vfs, &io, "/models/col-single.glb", single);
    let content = import_content(&vfs, &io, &path).unwrap();
    let model = &content.models[0];
    let collision = collider_of(&content, 0);
    assert_eq!(collision.hulls.len(), 1);
    assert_eq!(collision.hulls[0].vertices, HULL_NEAR.map(z_up).to_vec());
    assert_eq!(collision.hulls[0].indices, vec![0, 1, 2]);
    assert_eq!(model.nodes.len(), 3);
    assert_eq!(model.nodes[2].name, "COL-wall");
    assert_eq!(model.node_meshes, vec![(1, 0)]);
    assert_eq!(model.node_colliders, vec![(2, 0)]);
    assert_eq!(content.materials.len(), 1);
    assert_eq!(
        content.materials[0],
        default_material_named("col-single_material_default")
    );

    let compound = wall_with(&[
        hull_source("COL-wall-02", &HULL_FAR),
        hull_source("COL-wall-01", &HULL_NEAR),
    ]);
    let path = save(&vfs, &io, "/models/col-compound.glb", compound);
    let content = import_content(&vfs, &io, &path).unwrap();
    assert_eq!(content.models[0].colliders.len(), 2);
    assert_eq!(
        collider_of(&content, 0).hulls[0].vertices,
        HULL_FAR.map(z_up).to_vec()
    );
    assert_eq!(
        collider_of(&content, 1).hulls[0].vertices,
        HULL_NEAR.map(z_up).to_vec()
    );
    assert_eq!(content.models[0].node_meshes.len(), 1);
    assert_eq!(content.models[0].node_colliders, vec![(2, 0), (3, 1)]);

    let lone = wall_with(&[hull_source("COL-wall-01", &HULL_NEAR)]);
    let path = save(&vfs, &io, "/models/col-lone-numbered.glb", lone);
    let content = import_content(&vfs, &io, &path).unwrap();
    let collision = collider_of(&content, 0);
    assert_eq!(collision.hulls.len(), 1);
    assert_eq!(collision.hulls[0].vertices, HULL_NEAR.map(z_up).to_vec());

    let mixed = wall_with(&[
        hull_source("COL-wall", &HULL_NEAR),
        hull_source("COL-wall-01", &HULL_FAR),
    ]);
    let path = save(&vfs, &io, "/models/col-mixed.glb", mixed);
    let content = import_content(&vfs, &io, &path).unwrap();
    assert_eq!(content.models[0].colliders.len(), 2);
    assert_eq!(
        collider_of(&content, 0).hulls[0].vertices,
        HULL_NEAR.map(z_up).to_vec()
    );
    assert_eq!(
        collider_of(&content, 1).hulls[0].vertices,
        HULL_FAR.map(z_up).to_vec()
    );

    let unmatched = wall_with(&[hull_source("COL-other", &HULL_NEAR)]);
    let path = save(&vfs, &io, "/models/col-unmatched.glb", unmatched);
    let content = import_content(&vfs, &io, &path).unwrap();
    assert_eq!(content.models[0].nodes[2].name, "COL-other");
    assert_eq!(collider_of(&content, 0).hulls.len(), 1);

    let duplicate = wall_with(&[
        hull_source("COL-wall-01", &HULL_NEAR),
        hull_source("COL-wall-01", &HULL_FAR),
    ]);
    let path = save(&vfs, &io, "/models/col-duplicate.glb", duplicate);
    let content = import_content(&vfs, &io, &path).unwrap();
    assert_eq!(content.models[0].colliders.len(), 2);
    assert_eq!(
        collider_of(&content, 0).hulls[0].vertices,
        HULL_NEAR.map(z_up).to_vec()
    );
    assert_eq!(
        collider_of(&content, 1).hulls[0].vertices,
        HULL_FAR.map(z_up).to_vec()
    );

    let path = save(&vfs, &io, "/models/col-box.glb", closed_box());
    let asset = import_and_load(&vfs, &io, &path, &GeometryImportSettings::default());
    assert_eq!(asset.meshes.len(), 1);
    assert_eq!(asset.models[0].node_colliders, vec![(2, 0)]);
    assert_eq!(asset.collision_groups.len(), 1);
    assert_eq!(asset.collision_groups[0].first_collision_mesh, 0);
    assert_eq!(asset.collision_groups[0].collision_mesh_count, 1);
    assert_eq!(asset.collision_meshes.len(), 1);
    let collision = asset.collision_meshes[0];
    assert_eq!(hull_window(&asset, collision), CUBE.len());
    assert_eq!(collision.collision_triangles, 12);
    assert!(hull_volume(&asset, collision) > 0.0);
    let hull = hull_positions(&asset, collision);
    for corner in CUBE.map(z_up) {
        assert!(
            hull.iter()
                .any(|position| distance(*position, corner) < 1e-5),
            "the hull is missing the corner {corner:?}"
        );
    }

    let path = save(&vfs, &io, "/models/col-boxes.glb", compound_box());
    let asset = import_and_load(&vfs, &io, &path, &GeometryImportSettings::default());
    assert_eq!(asset.models[0].node_colliders, vec![(2, 0), (3, 1)]);
    assert_eq!(asset.collision_groups.len(), 2);
    assert_eq!(asset.collision_groups[0].first_collision_mesh, 0);
    assert_eq!(asset.collision_groups[1].first_collision_mesh, 1);
    assert_eq!(asset.collision_meshes.len(), 2);
    assert_eq!(asset.collision_meshes[0].first_collision_vertex, 0);
    assert_eq!(
        asset.collision_meshes[1].first_collision_vertex,
        CUBE.len() as u32
    );
    assert_eq!(
        asset.collision_vertices.len(),
        CUBE.len() * asset.collision_meshes.len()
    );
}

#[test]
fn a_collision_object_does_not_resolve_to_a_mesh_name() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let wall_mesh = fixture.triangle_mesh();
    let wall = fixture.mesh_node("wall", wall_mesh);
    let door_mesh = fixture.triangle_mesh();
    let door = fixture.mesh_node("wall_door", door_mesh);
    let primitive = fixture.primitive(PrimitiveData {
        positions: &HULL_NEAR,
        indices: Some(&[0, 1, 2]),
        ..Default::default()
    });
    let hull_mesh = fixture.mesh("COL-wall_door-01", vec![primitive]);
    let hull = fixture.mesh_node("COL-wall_door-01", hull_mesh);
    let far = fixture.primitive(PrimitiveData {
        positions: &HULL_FAR,
        indices: Some(&[0, 1, 2]),
        ..Default::default()
    });
    let far_mesh = fixture.mesh("COL-wall_door-02", vec![far]);
    let far = fixture.mesh_node("COL-wall_door-02", far_mesh);
    let group = fixture.node("group");
    fixture.children(group, &[wall, door, hull, far]);
    fixture.scene(&[group]);
    let path = save(&vfs, &io, "/models/col-longest.glb", fixture.glb());

    let content = import_content(&vfs, &io, &path).unwrap();
    let model = &content.models[0];

    assert_eq!(model.meshes.len(), 2);
    assert_eq!(model.meshes[0].name, "wall");
    assert_eq!(model.meshes[1].name, "wall_door");
    assert_eq!(model.colliders.len(), 2);
    assert_eq!(model.node_colliders, vec![(3, 0), (4, 1)]);
    assert_eq!(
        collider_of(&content, 0).hulls[0].vertices,
        HULL_NEAR.map(z_up).to_vec()
    );
    assert_eq!(
        collider_of(&content, 1).hulls[0].vertices,
        HULL_FAR.map(z_up).to_vec()
    );
}

#[test]
fn a_collision_object_keeps_its_own_transform() {
    let (vfs, io) = writable_vfs();

    let mut nested = Fixture::new();
    let mesh = nested.triangle_mesh();
    let wall = nested.mesh_node("wall", mesh);
    let primitive = nested.primitive(PrimitiveData {
        positions: &HULL_NEAR,
        indices: Some(&[0, 1, 2]),
        ..Default::default()
    });
    let hull_mesh = nested.mesh("COL-wall", vec![primitive]);
    let hull = nested.mesh_node("COL-wall", hull_mesh);
    nested.children(wall, &[hull]);
    let group = nested.node("group");
    nested.translate(group, [0.0, 2.0, 0.0]);
    nested.children(group, &[wall]);
    nested.scene(&[group]);
    let path = save(&vfs, &io, "/models/col-nested.glb", nested.glb());

    let content = import_content(&vfs, &io, &path).unwrap();
    assert_eq!(collider_of(&content, 0).hulls.len(), 1);
    assert_eq!(content.models[0].node_colliders, vec![(2, 0)]);
    assert_eq!(content.models[0].nodes[1].children, vec![2]);

    let mut moved = Fixture::new();
    let mesh = moved.triangle_mesh();
    let wall = moved.mesh_node("wall", mesh);
    let primitive = moved.primitive(PrimitiveData {
        positions: &HULL_NEAR,
        indices: Some(&[0, 1, 2]),
        ..Default::default()
    });
    let hull_mesh = moved.mesh("COL-wall", vec![primitive]);
    let hull = moved.mesh_node("COL-wall", hull_mesh);
    moved.translate(hull, [0.0, 1.0, 0.0]);
    let group = moved.node("group");
    moved.translate(group, [0.0, 2.0, 0.0]);
    moved.children(group, &[wall, hull]);
    moved.scene(&[group]);
    let path = save(&vfs, &io, "/models/col-moved.glb", moved.glb());

    let content = import_content(&vfs, &io, &path).unwrap();
    assert_eq!(collider_of(&content, 0).hulls.len(), 1);
    assert_eq!(content.models[0].node_colliders, vec![(2, 0)]);
    assert_eq!(
        content.models[0].nodes[2].transform.translate,
        [0.0, 0.0, 1.0]
    );
}

#[test]
fn an_invalid_collision_object_fails() {
    let (vfs, io) = writable_vfs();

    let mut with_child = Fixture::new();
    let mesh = with_child.triangle_mesh();
    let wall = with_child.mesh_node("wall", mesh);
    let primitive = with_child.primitive(PrimitiveData {
        positions: &HULL_NEAR,
        indices: Some(&[0, 1, 2]),
        ..Default::default()
    });
    let hull_mesh = with_child.mesh("COL-wall", vec![primitive]);
    let hull = with_child.mesh_node("COL-wall", hull_mesh);
    let child = with_child.node("child");
    with_child.children(hull, &[child]);
    let group = with_child.node("group");
    with_child.children(group, &[wall, hull]);
    with_child.scene(&[group]);
    let path = save(&vfs, &io, "/models/col-children.glb", with_child.glb());

    match import_content(&vfs, &io, &path) {
        Err(AssetImportError::Geometry(rejection)) => assert_eq!(
            rejection,
            Rejection::CollisionHasChildren {
                object: String::from("COL-wall"),
            }
        ),
        other => panic!("a collision object with children imported as {other:?}"),
    }

    let mut without_triangles = Fixture::new();
    let mesh = without_triangles.triangle_mesh();
    let wall = without_triangles.mesh_node("wall", mesh);
    let hull_mesh = without_triangles.mesh("COL-wall", Vec::new());
    let hull = without_triangles.mesh_node("COL-wall", hull_mesh);
    let group = without_triangles.node("group");
    without_triangles.children(group, &[wall, hull]);
    without_triangles.scene(&[group]);
    let path = save(
        &vfs,
        &io,
        "/models/col-no-triangles.glb",
        without_triangles.glb(),
    );

    match import_content(&vfs, &io, &path) {
        Err(AssetImportError::Geometry(rejection)) => assert_eq!(
            rejection,
            Rejection::CollisionWithoutTriangles {
                object: String::from("COL-wall"),
            }
        ),
        other => panic!("a collision object with no triangles imported as {other:?}"),
    }

    let mut root = Fixture::new();
    let primitive = root.primitive(PrimitiveData {
        positions: &HULL_NEAR,
        indices: Some(&[0, 1, 2]),
        ..Default::default()
    });
    let hull_mesh = root.mesh("COL-wall", vec![primitive]);
    let hull = root.mesh_node("COL-wall", hull_mesh);
    root.scene(&[hull]);
    let path = save(&vfs, &io, "/models/col-root.glb", root.glb());

    match import_content(&vfs, &io, &path) {
        Err(AssetImportError::Geometry(rejection)) => assert_eq!(
            rejection,
            Rejection::CollisionIsRoot {
                object: String::from("COL-wall"),
            }
        ),
        other => panic!("a root collision object imported as {other:?}"),
    }

    let mut without_mesh = Fixture::new();
    let mesh = without_mesh.triangle_mesh();
    let wall = without_mesh.mesh_node("wall", mesh);
    let hull = without_mesh.node("COL-wall");
    let group = without_mesh.node("group");
    without_mesh.children(group, &[wall, hull]);
    without_mesh.scene(&[group]);
    let path = save(&vfs, &io, "/models/col-no-mesh.glb", without_mesh.glb());

    match import_content(&vfs, &io, &path) {
        Err(AssetImportError::Geometry(rejection)) => assert_eq!(
            rejection,
            Rejection::CollisionWithoutMesh {
                object: String::from("COL-wall"),
            }
        ),
        other => panic!("a collision object without a mesh imported as {other:?}"),
    }
}

#[test]
fn a_collision_belongs_to_a_node_and_not_a_detail_level() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let mesh = fixture.triangle_mesh();
    let low = fixture.mesh_node("wall", mesh);
    let high = fixture.mesh_node("wall-50", mesh);
    let primitive = fixture.primitive(PrimitiveData {
        positions: &HULL_NEAR,
        indices: Some(&[0, 1, 2]),
        ..Default::default()
    });
    let hull_mesh = fixture.mesh("COL-wall", vec![primitive]);
    let hull = fixture.mesh_node("COL-wall", hull_mesh);
    let group = fixture.node("group");
    fixture.children(group, &[low, high, hull]);
    fixture.scene(&[group]);
    let path = save(&vfs, &io, "/models/col-details.glb", fixture.glb());

    let content = import_content(&vfs, &io, &path).unwrap();
    let model = &content.models[0];

    assert_eq!(model.meshes.len(), 1);
    assert_eq!(model.meshes[0].details.len(), 2);
    assert_eq!(model.node_meshes, vec![(1, 0)]);
    assert_eq!(model.node_colliders, vec![(2, 0)]);
    let collision = collider_of(&content, 0);
    assert_eq!(collision.hulls.len(), 1);
    assert_eq!(collision.hulls[0].vertices, HULL_NEAR.map(z_up).to_vec());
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

fn first_primitive(
    content: &GeometryContent,
    model: usize,
) -> &assets_pipeline::content::PrimitiveContent {
    &first_detail(content, model)[0]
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
