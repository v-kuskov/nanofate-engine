use assets::{GlbImageSelector, ImageAssetId, ImageAssetPath, ImageAssetPurpose};
use assets_pipeline::{
    AssetImportError,
    content::{GeometryContent, GeometryImporter, MaterialContent},
};
use async_pool::Executor;
use bytes::Bytes;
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

fn import(vfs: &Vfs, io: &Executor, path: &VfsPath) -> Result<GeometryContent, AssetImportError> {
    io.block_on(GeometryImporter::new(vfs).import(path))
}

fn z_up(vector: [f32; 3]) -> [f32; 3] {
    [vector[0], -vector[2], vector[1]]
}

fn difference(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {
    [left[0] - right[0], left[1] - right[1], left[2] - right[2]]
}

fn normalized(vector: [f32; 3]) -> [f32; 3] {
    let length = vector.iter().map(|value| value * value).sum::<f32>().sqrt();
    vector.map(|value| value / length)
}

fn triangle_normal(positions: [[f32; 3]; 3]) -> [f32; 3] {
    let first = difference(positions[1], positions[0]);
    let second = difference(positions[2], positions[0]);
    normalized([
        first[1] * second[2] - first[2] * second[1],
        first[2] * second[0] - first[0] * second[2],
        first[0] * second[1] - first[1] * second[0],
    ])
}

fn triangle_tangent(positions: [[f32; 3]; 3], uvs: [[f32; 2]; 3]) -> [f32; 3] {
    let first = difference(positions[1], positions[0]);
    let second = difference(positions[2], positions[0]);
    let du_first = uvs[1][0] - uvs[0][0];
    let dv_first = uvs[1][1] - uvs[0][1];
    let du_second = uvs[2][0] - uvs[0][0];
    let dv_second = uvs[2][1] - uvs[0][1];
    let determinant = du_first * dv_second - du_second * dv_first;
    normalized(
        [0, 1, 2].map(|axis| (first[axis] * dv_second - second[axis] * dv_first) / determinant),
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
    vector.iter().map(|value| value * value).sum::<f32>().sqrt()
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

    let error = import(&vfs, &io, &path).unwrap_err();

    assert!(matches!(error, AssetImportError::Vfs(_)));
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

    let error = import(&vfs, &io, &path).unwrap_err();

    assert!(matches!(error, AssetImportError::Geometry(_)));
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

    let content = import(&vfs, &io, &path).unwrap();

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

    let content = import(&vfs, &io, &path).unwrap();

    assert_eq!(content.models[0].name, "thing_0");
}

#[test]
fn node_forest_is_explicit() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let mesh = fixture.triangle_mesh();
    let leaf = fixture.mesh_node("leaf", mesh);
    let empty = fixture.node("empty");
    let group = fixture.node("group");
    fixture.children(group, &[leaf, empty]);
    fixture.scene(&[group]);
    let path = save(&vfs, &io, "/models/forest.glb", fixture.glb());

    let content = import(&vfs, &io, &path).unwrap();
    let model = &content.models[0];

    assert_eq!(model.roots, vec![0]);
    assert_eq!(model.nodes.len(), 3);
    assert_eq!(model.nodes[0].name, "group");
    assert_eq!(model.nodes[0].children, vec![1, 2]);
    assert!(model.nodes[1].children.is_empty());
    assert!(model.nodes[2].children.is_empty());
    assert_eq!(model.node_meshes, vec![(1, 0)]);
    assert_eq!(model.meshes.len(), 1);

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

    let content = import(&vfs, &io, &path).unwrap();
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
        ("skins", skin_glb()),
        ("morph targets", morph_glb()),
        ("animations", animation_glb()),
        ("points", mode_glb(Mode::Points)),
        ("lines", mode_glb(Mode::Lines)),
        ("line loops", mode_glb(Mode::LineLoop)),
        ("line strips", mode_glb(Mode::LineStrip)),
        ("triangle strips", mode_glb(Mode::TriangleStrip)),
        ("triangle fans", mode_glb(Mode::TriangleFan)),
        (
            "shear",
            matrix_glb([
                1.0, 0.0, 0.0, 0.0, 0.5, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
            ]),
        ),
        ("zero scale", zero_scale_glb()),
        ("second UV set", second_uv_glb()),
        ("normal map without UV set 0", normal_map_glb(None)),
        ("KHR_texture_transform", texture_transform_glb()),
    ];
    let (vfs, io) = writable_vfs();

    for (index, (feature, data)) in cases.into_iter().enumerate() {
        let path = save(&vfs, &io, &format!("/models/case{index}.glb"), data);
        match import(&vfs, &io, &path) {
            Err(AssetImportError::UnsupportedFeature(reason)) => {
                assert!(
                    reason.contains(feature),
                    "{reason:?} does not name {feature:?}"
                );
            }
            other => panic!("{feature:?} imported as {other:?}"),
        }
    }
}

#[test]
fn normal_mapped_triangle_with_uvs_is_accepted() {
    let (vfs, io) = writable_vfs();
    let path = save(&vfs, &io, "/models/normal.glb", normal_map_glb(Some(&UVS)));

    let content = import(&vfs, &io, &path).unwrap();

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

    let content = import(&vfs, &io, &path).unwrap();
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

    let content = import(&vfs, &io, &path).unwrap();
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

    let content = import(&vfs, &io, &path).unwrap();
    let model = &content.models[0];
    let details = &model.meshes[0].details;

    assert_eq!(
        details
            .iter()
            .map(|detail| detail.threshold)
            .collect::<Vec<_>>(),
        vec![50, 0]
    );
    assert!(details.iter().all(|detail| detail.primitives.is_some()));
    assert_eq!(model.meshes.len(), 1);
    assert_eq!(model.meshes[0].name, "a");
    assert_eq!(model.nodes.len(), 2);
    assert_eq!(model.nodes[1].name, "a");
    assert_eq!(model.node_meshes, vec![(1, 0)]);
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

    let error = import(&vfs, &io, &path).unwrap_err();

    match error {
        AssetImportError::Geometry(reason) => assert!(reason.contains("threshold"), "{reason}"),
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

    let content = import(&vfs, &io, &path).unwrap();
    let model = &content.models[0];

    assert_eq!(model.nodes[0].name, "wall");
    assert_eq!(model.meshes[0].details.len(), 1);
    assert_eq!(model.meshes[0].details[0].threshold, 0);
}

#[test]
fn a_suffix_outside_the_threshold_range_is_a_normal_name() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let mesh = fixture.triangle_mesh();
    let node = fixture.mesh_node("wall-101", mesh);
    fixture.scene(&[node]);
    let path = save(&vfs, &io, "/models/out-of-range.glb", fixture.glb());

    let content = import(&vfs, &io, &path).unwrap();
    let model = &content.models[0];

    assert_eq!(model.nodes[0].name, "wall-101");
    assert_eq!(model.meshes[0].details.len(), 1);
    assert_eq!(model.meshes[0].details[0].threshold, 0);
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

    let content = import(&vfs, &io, &path).unwrap();
    let details = &content.models[0].meshes[0].details;

    assert_eq!(details[0].threshold, 50);
    assert!(details[0].primitives.is_some());
    assert_eq!(details[1].threshold, 0);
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

    let error = import(&vfs, &io, &path).unwrap_err();

    assert!(matches!(error, AssetImportError::Geometry(_)));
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

    let content = import(&vfs, &io, &path).unwrap();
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

    let content = import(&vfs, &io, &path).unwrap();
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

    let error = import(&vfs, &io, &path).unwrap_err();

    match error {
        AssetImportError::Geometry(reason) => assert!(reason.contains("wall"), "{reason}"),
        other => panic!("imported as {other:?}"),
    }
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

    let content = import(&vfs, &io, &path).unwrap();

    assert_eq!(content.models.len(), 2);
    assert_eq!(content.models[0].meshes[0].name, "wall");
    assert_eq!(content.models[1].meshes[0].name, "wall");
    assert_eq!(content.models[0].nodes[2].name, "group");
    assert_eq!(content.models[0].nodes[3].name, "group");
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

    let error = import(&vfs, &io, &path).unwrap_err();

    assert!(matches!(error, AssetImportError::Geometry(_)));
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

    let error = import(&vfs, &io, &path).unwrap_err();

    assert!(matches!(error, AssetImportError::Geometry(_)));
}

#[test]
fn authored_levels_only() {
    let (vfs, io) = writable_vfs();
    let mut fixture = Fixture::new();
    let mesh = fixture.triangle_mesh();
    let node = fixture.mesh_node("wall", mesh);
    fixture.scene(&[node]);
    let path = save(&vfs, &io, "/models/authored.glb", fixture.glb());

    let content = import(&vfs, &io, &path).unwrap();
    let details = &content.models[0].meshes[0].details;

    assert_eq!(details.len(), 1);
    assert_eq!(details[0].threshold, 0);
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

    let content = import(&vfs, &io, &path).unwrap();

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

    let content = import(&vfs, &io, &path).unwrap();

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
    assert_eq!(content.materials, vec![expected, default_material()]);

    let painted = first_primitive(&content, 0).material;
    let plain = first_primitive(&content, 1).material;
    assert_eq!((painted, plain), (0, 1));

    let map = content.materials[0].base_color_map.as_ref().unwrap();
    assert_eq!(map.purpose(), ImageAssetPurpose::Texture);
    assert!(map.need_mips());
    assert!(!map.need_compression());
}

#[test]
fn materials_are_global_and_deduplicated() {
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

    let content = import(&vfs, &io, &path).unwrap();

    assert_eq!(content.materials.len(), 1);
    assert_eq!(content.materials[0].name, "shared");
    let mut referenced = Vec::new();
    for model in &content.models {
        for mesh in &model.meshes {
            for primitive in mesh.details[0].primitives.as_ref().unwrap() {
                referenced.push(primitive.material);
            }
        }
    }
    assert_eq!(referenced, vec![0, 0, 0]);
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

    let content = import(&vfs, &io, &path).unwrap();

    assert_eq!(content.materials.len(), 2);
    assert_eq!(
        content.materials[0].base_color_map,
        Some(map_id(&path, 0, ImageAssetPurpose::Texture))
    );
    assert_eq!(content.materials[1], default_material());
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

    let content = import(&vfs, &io, &path).unwrap();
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

    let content = import(&vfs, &io, &path).unwrap();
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

    for (index, indices) in [&[0u32, 1, 3][..], &[0u32, 1][..]].into_iter().enumerate() {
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

        match import(&vfs, &io, &path) {
            Err(AssetImportError::Geometry(_)) => {}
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

fn collision_of(content: &GeometryContent) -> &assets_pipeline::content::CollisionContent {
    content.models[0].meshes[0]
        .collision
        .as_ref()
        .expect("the mesh has a collision source")
}

#[test]
fn collision_names() {
    let (vfs, io) = writable_vfs();

    let single = wall_with(&[hull_source("COL-wall", &HULL_NEAR)]);
    let path = save(&vfs, &io, "/models/col-single.glb", single);
    let content = import(&vfs, &io, &path).unwrap();
    let model = &content.models[0];
    let collision = collision_of(&content);
    assert_eq!(collision.hulls.len(), 1);
    assert_eq!(collision.hulls[0].vertices, HULL_NEAR.map(z_up).to_vec());
    assert_eq!(collision.hulls[0].indices, vec![0, 1, 2]);
    assert_eq!(model.nodes.len(), 2);
    assert!(
        model
            .nodes
            .iter()
            .all(|node| !node.name.starts_with("COL-"))
    );
    assert_eq!(model.node_meshes, vec![(1, 0)]);
    assert_eq!(content.materials.len(), 1);
    assert_eq!(content.materials[0], default_material());

    let compound = wall_with(&[
        hull_source("COL-wall-02", &HULL_FAR),
        hull_source("COL-wall-01", &HULL_NEAR),
    ]);
    let path = save(&vfs, &io, "/models/col-compound.glb", compound);
    let content = import(&vfs, &io, &path).unwrap();
    let collision = collision_of(&content);
    assert_eq!(collision.hulls.len(), 2);
    assert_eq!(collision.hulls[0].vertices, HULL_NEAR.map(z_up).to_vec());
    assert_eq!(collision.hulls[1].vertices, HULL_FAR.map(z_up).to_vec());
    assert_eq!(content.models[0].node_meshes.len(), 1);

    let mixed = wall_with(&[
        hull_source("COL-wall", &HULL_NEAR),
        hull_source("COL-wall-01", &HULL_FAR),
    ]);
    let path = save(&vfs, &io, "/models/col-mixed.glb", mixed);
    match import(&vfs, &io, &path) {
        Err(AssetImportError::Geometry(reason)) => assert!(reason.contains("wall"), "{reason}"),
        other => panic!("a mixed pair imported as {other:?}"),
    }

    let unmatched = wall_with(&[hull_source("COL-other", &HULL_NEAR)]);
    let path = save(&vfs, &io, "/models/col-unmatched.glb", unmatched);
    match import(&vfs, &io, &path) {
        Err(AssetImportError::Geometry(reason)) => {
            assert!(reason.contains("COL-other"), "{reason}");
        }
        other => panic!("an unmatched name imported as {other:?}"),
    }

    let duplicate = wall_with(&[
        hull_source("COL-wall-01", &HULL_NEAR),
        hull_source("COL-wall-01", &HULL_FAR),
    ]);
    let path = save(&vfs, &io, "/models/col-duplicate.glb", duplicate);
    match import(&vfs, &io, &path) {
        Err(AssetImportError::Geometry(_)) => {}
        other => panic!("a duplicate hull index imported as {other:?}"),
    }
}

#[test]
fn a_collision_name_resolves_to_the_longest_mesh_name() {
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
    let group = fixture.node("group");
    fixture.children(group, &[wall, door, hull]);
    fixture.scene(&[group]);
    let path = save(&vfs, &io, "/models/col-longest.glb", fixture.glb());

    let content = import(&vfs, &io, &path).unwrap();
    let model = &content.models[0];

    assert_eq!(model.meshes.len(), 2);
    assert_eq!(model.meshes[0].name, "wall");
    assert!(model.meshes[0].collision.is_none());
    assert_eq!(model.meshes[1].name, "wall_door");
    let collision = model.meshes[1].collision.as_ref().unwrap();
    assert_eq!(collision.hulls.len(), 1);
    assert_eq!(collision.hulls[0].vertices, HULL_NEAR.map(z_up).to_vec());
}

#[test]
fn a_collision_object_must_share_the_world_transform() {
    let (vfs, io) = writable_vfs();

    let mut accepted = Fixture::new();
    let mesh = accepted.triangle_mesh();
    let wall = accepted.mesh_node("wall", mesh);
    let primitive = accepted.primitive(PrimitiveData {
        positions: &HULL_NEAR,
        indices: Some(&[0, 1, 2]),
        ..Default::default()
    });
    let hull_mesh = accepted.mesh("COL-wall", vec![primitive]);
    let hull = accepted.mesh_node("COL-wall", hull_mesh);
    accepted.children(wall, &[hull]);
    let group = accepted.node("group");
    accepted.translate(group, [0.0, 2.0, 0.0]);
    accepted.children(group, &[wall]);
    accepted.scene(&[group]);
    let path = save(&vfs, &io, "/models/col-nested.glb", accepted.glb());

    let content = import(&vfs, &io, &path).unwrap();
    assert_eq!(collision_of(&content).hulls.len(), 1);
    assert!(content.models[0].nodes[1].children.is_empty());

    let mut rejected = Fixture::new();
    let mesh = rejected.triangle_mesh();
    let wall = rejected.mesh_node("wall", mesh);
    let primitive = rejected.primitive(PrimitiveData {
        positions: &HULL_NEAR,
        indices: Some(&[0, 1, 2]),
        ..Default::default()
    });
    let hull_mesh = rejected.mesh("COL-wall", vec![primitive]);
    let hull = rejected.mesh_node("COL-wall", hull_mesh);
    rejected.translate(hull, [0.0, 1.0, 0.0]);
    let group = rejected.node("group");
    rejected.translate(group, [0.0, 2.0, 0.0]);
    rejected.children(group, &[wall, hull]);
    rejected.scene(&[group]);
    let path = save(&vfs, &io, "/models/col-moved.glb", rejected.glb());

    match import(&vfs, &io, &path) {
        Err(AssetImportError::Geometry(reason)) => {
            assert!(reason.contains("transform"), "{reason}")
        }
        other => panic!("a moved collision object imported as {other:?}"),
    }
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

    match import(&vfs, &io, &path) {
        Err(AssetImportError::Geometry(_)) => {}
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

    match import(&vfs, &io, &path) {
        Err(AssetImportError::Geometry(_)) => {}
        other => panic!("a collision object with no triangles imported as {other:?}"),
    }
}

#[test]
fn a_collision_belongs_to_the_mesh_and_not_a_detail_level() {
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

    let content = import(&vfs, &io, &path).unwrap();
    let model = &content.models[0];

    assert_eq!(model.meshes.len(), 1);
    assert_eq!(model.meshes[0].details.len(), 2);
    assert_eq!(model.node_meshes, vec![(1, 0)]);
    let collision = model.meshes[0].collision.as_ref().unwrap();
    assert_eq!(collision.hulls.len(), 1);
    assert_eq!(collision.hulls[0].vertices, HULL_NEAR.map(z_up).to_vec());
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
