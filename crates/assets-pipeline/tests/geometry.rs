use assets_pipeline::{
    AssetImportError,
    content::{GeometryContent, GeometryImporter},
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
    assert_eq!(primitives[0].vertices[1].position, [4.0, 5.0, 6.0]);
    assert_eq!(primitives[0].vertices[2].position, [0.0, 0.0, 0.0]);
}
