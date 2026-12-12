// SPDX-License-Identifier: GPL-3.0-or-later

use assets_pipeline::{
    AssetImportError,
    content::{
        ContentImporter, Geometry, GeometryContent, GeometryContentParts, GeometryImporter,
        GeometryIndex, Image, ImageData, ImageIndex, Material, MaterialIndex, Node, NodeIndex,
        Primitive, ROOT_NAME, Reads, UvSet,
    },
};
use gltf::json::{
    self, Accessor, Index, Root,
    accessor::{ComponentType, GenericComponentType, IndexComponentType, Type, sparse},
    buffer,
    mesh::{Mode, Semantic},
    scene,
    validation::{Checked, USize64},
};
use std::{collections::BTreeMap, sync::Arc};
use vfs::{MemorySource, Mount, MountPoint, PathError, Vfs, VfsPath};

fn writable_vfs() -> Vfs {
    let source = Arc::new(MemorySource::new());
    let mut builder = Vfs::builder("assets-pipeline-tests", "assets-pipeline").unwrap();
    builder.mount(Mount {
        point: MountPoint::new("/").unwrap(),
        sources: vec![source],
    });
    builder.build()
}

fn save(vfs: &Vfs, path: &str, data: Vec<u8>) -> VfsPath {
    let path = VfsPath::new(path).unwrap();
    vfs.save(&path, &data).unwrap();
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
    extra_uvs: Option<(u32, &'a [[f32; 2]])>,
    tangents: Option<&'a [[f32; 4]]>,
    indices: Option<&'a [u32]>,
    mode: Option<Mode>,
    material: Option<Index<json::Material>>,
    morph: Option<&'a [[f32; 3]]>,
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

    fn vec4(&mut self, values: &[[f32; 4]]) -> Index<Accessor> {
        let data = floats(values.iter().flat_map(|value| value.iter().copied()));
        self.accessor(&data, values.len(), Type::Vec4, None)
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
        if let Some(tangents) = data.tangents {
            attributes.insert(Checked::Valid(Semantic::Tangents), self.vec4(tangents));
        }
        if let Some((set, uvs)) = data.extra_uvs {
            attributes.insert(Checked::Valid(Semantic::TexCoords(set)), self.vec2(uvs));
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
            targets: data.morph.map(|positions| {
                vec![json::mesh::MorphTarget {
                    positions: Some(self.vec3(positions)),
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

    fn unnamed_node(&mut self) -> Index<scene::Node> {
        self.root.push(scene::Node::default())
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

    fn skin_node(
        &mut self,
        name: &str,
        mesh: Index<json::mesh::Mesh>,
        skin: Index<json::Skin>,
    ) -> Index<scene::Node> {
        self.root.push(scene::Node {
            name: Some(name.to_owned()),
            mesh: Some(mesh),
            skin: Some(skin),
            ..Default::default()
        })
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

    fn unnamed_image(&mut self, uri: &str) -> Index<json::Image> {
        self.root.push(json::Image {
            buffer_view: None,
            extensions: None,
            extras: Default::default(),
            mime_type: None,
            name: None,
            uri: Some(uri.to_owned()),
        })
    }

    fn image_view(&mut self, name: &str, mime_type: &str, data: &[u8]) -> Index<json::Image> {
        let view = self.view(data);
        self.root.push(json::Image {
            buffer_view: Some(view),
            extensions: None,
            extras: Default::default(),
            mime_type: Some(json::image::MimeType(mime_type.to_owned())),
            name: Some(name.to_owned()),
            uri: None,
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
        let scene = self.extra_scene(roots);
        self.root.scene = Some(scene);
    }

    fn extra_scene(&mut self, roots: &[Index<scene::Node>]) -> Index<scene::Scene> {
        self.root.push(scene::Scene {
            extensions: None,
            extras: Default::default(),
            name: None,
            nodes: roots.to_vec(),
        })
    }

    fn push_buffer(&mut self) {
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
    }

    fn glb(mut self) -> Vec<u8> {
        self.push_buffer();
        let json = json::serialize::to_string(&self.root).unwrap();
        glb_container(&json, &self.bin)
    }

    fn gltf(mut self) -> Vec<u8> {
        self.push_buffer();
        json::serialize::to_string(&self.root).unwrap().into_bytes()
    }
}

const TRIANGLE: [[f32; 3]; 3] = [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
const SHIFTED: [[f32; 3]; 3] = [[1.0, 1.0, 0.0], [2.0, 0.0, 0.0], [1.0, 0.0, 1.0]];
const NORMALS: [[f32; 3]; 3] = [[0.0, 1.0, 0.0], [0.0, 1.0, 0.0], [0.0, 1.0, 0.0]];
const UVS: [[f32; 2]; 3] = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];
const SECOND_UVS: [[f32; 2]; 3] = [[0.5, 0.5], [0.25, 0.75], [0.125, 0.375]];
const TANGENTS: [[f32; 4]; 3] = [[1.0, 0.0, 0.0, 1.0]; 3];

fn texture_info(texture: Index<json::Texture>) -> json::texture::Info {
    json::texture::Info {
        index: texture,
        tex_coord: 0,
        extensions: None,
        extras: Default::default(),
    }
}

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

fn import(vfs: &Vfs, path: &VfsPath) -> Result<GeometryContent, AssetImportError> {
    GeometryImporter::new(vfs).import_recording(path, &Reads::new())
}

fn single_primitive(
    vfs: &Vfs,
    name: &str,
    data: PrimitiveData<'_>,
) -> Result<GeometryContent, AssetImportError> {
    let mut fixture = Fixture::new();
    let primitive = fixture.primitive(data);
    let mesh = fixture.mesh("mesh", vec![primitive]);
    let node = fixture.mesh_node("node", mesh);
    fixture.scene(&[node]);
    let path = save(vfs, &format!("/{name}.glb"), fixture.glb());
    import(vfs, &path)
}

#[test]
fn imports_the_default_scene() {
    let vfs = writable_vfs();
    let mut fixture = Fixture::new();
    let default = fixture.node("default");
    let other = fixture.node("other");
    fixture.scene(&[default]);
    fixture.extra_scene(&[other]);
    let path = save(&vfs, "/model.glb", fixture.glb());

    let content = import(&vfs, &path).unwrap();

    assert_eq!(content.root(), NodeIndex::new(0));
    assert_eq!(content.nodes().len(), 2);
    assert_eq!(content.nodes()[0].name, ROOT_NAME);
    assert_eq!(content.nodes()[0].children, vec![NodeIndex::new(1)]);
    assert_eq!(content.nodes()[1].name, "default");

    let mut fixture = Fixture::new();
    let node = fixture.node("scene");
    fixture.extra_scene(&[node]);
    let path = save(&vfs, "/no_scene.glb", fixture.glb());

    assert!(matches!(
        import(&vfs, &path),
        Err(AssetImportError::MissingData)
    ));
}

#[test]
fn unnamed_objects_get_generated_names() {
    let vfs = writable_vfs();
    let mut fixture = Fixture::new();
    let first = fixture.unnamed_node();
    let second = fixture.unnamed_node();
    let named = fixture.node("named");
    fixture.material(json::Material::default());
    fixture.unnamed_image("textures/base.png");
    fixture.scene(&[first, second, named]);
    let path = save(&vfs, "/model.glb", fixture.glb());

    let content = import(&vfs, &path).unwrap();

    let names = content
        .nodes()
        .iter()
        .map(|node| node.name.as_str())
        .collect::<Vec<_>>();
    assert!(names.iter().all(|name| !name.is_empty()));
    assert_eq!(names, vec![ROOT_NAME, "model_0", "model_1", "named"]);
    assert_eq!(content.materials()[0].name, "model_material_0");
    assert_eq!(content.images()[0].name, "model_image_0");
}

fn content_node(name: &str) -> Node {
    Node {
        name: name.to_owned(),
        translate: [0.0; 3],
        rotate: [0.0, 0.0, 0.0, 1.0],
        scale: [1.0; 3],
        children: Vec::new(),
        geometry: None,
    }
}

/// Returns the one root node of a content, with `children`.
fn content_root(children: &[NodeIndex]) -> Node {
    let mut node = content_node(ROOT_NAME);
    node.children = children.to_vec();
    node
}

fn content_geometry(material: Option<MaterialIndex>) -> Geometry {
    Geometry {
        primitives: vec![Primitive {
            material,
            positions: vec![[0.0; 3]; 3],
            normals: None,
            uv_sets: Vec::new(),
            indices: None,
        }],
    }
}

fn content_material(name: &str, base_color_map: Option<ImageIndex>) -> Material {
    Material {
        name: name.to_owned(),
        base_color: [1.0; 4],
        metallic: 1.0,
        roughness: 1.0,
        emissive_color: [0.0; 3],
        emissive_power: 1.0,
        base_color_map,
        metallic_roughness_map: None,
        normal_map: None,
        occlusion_map: None,
        emissive_map: None,
    }
}

fn content_image(name: &str) -> Image {
    Image {
        name: name.to_owned(),
        data: ImageData::Embedded(Vec::new()),
    }
}

fn content_parts() -> GeometryContentParts {
    GeometryContentParts {
        nodes: Vec::new(),
        geometries: Vec::new(),
        materials: Vec::new(),
        images: Vec::new(),
    }
}

fn assemble(parts: GeometryContentParts) -> Result<GeometryContent, AssetImportError> {
    GeometryContent::assemble(VfsPath::new("/models/content.glb").unwrap(), parts)
}

#[test]
fn invalid_content_is_rejected() {
    let mut duplicate = content_parts();
    duplicate.nodes = vec![
        content_root(&[NodeIndex::new(1), NodeIndex::new(2)]),
        content_node("dup"),
        content_node("dup"),
    ];
    assert!(matches!(
        assemble(duplicate).unwrap_err(),
        AssetImportError::InvalidContent
    ));

    let mut out_of_order = content_parts();
    let mut parent = content_node("parent");
    parent.children = vec![NodeIndex::new(0)];
    out_of_order.nodes = vec![content_root(&[]), parent];
    assert!(matches!(
        assemble(out_of_order).unwrap_err(),
        AssetImportError::InvalidContent
    ));

    let mut renamed_root = content_parts();
    renamed_root.nodes = vec![content_node("root")];
    assert!(matches!(
        assemble(renamed_root).unwrap_err(),
        AssetImportError::InvalidContent
    ));

    let mut root_with_geometry = content_parts();
    let mut root = content_root(&[]);
    root.geometry = Some(GeometryIndex::new(0));
    root_with_geometry.nodes = vec![root];
    root_with_geometry.geometries = vec![content_geometry(None)];
    assert!(matches!(
        assemble(root_with_geometry).unwrap_err(),
        AssetImportError::InvalidContent
    ));

    let mut root_with_transform = content_parts();
    let mut root = content_root(&[]);
    root.translate = [1.0, 0.0, 0.0];
    root_with_transform.nodes = vec![root];
    assert!(matches!(
        assemble(root_with_transform).unwrap_err(),
        AssetImportError::InvalidContent
    ));

    let mut child_out_of_range = content_parts();
    child_out_of_range.nodes = vec![content_root(&[NodeIndex::new(1)])];
    assert!(matches!(
        assemble(child_out_of_range).unwrap_err(),
        AssetImportError::InvalidContent
    ));

    let mut orphan = content_parts();
    orphan.nodes = vec![
        content_root(&[NodeIndex::new(1)]),
        content_node("reached"),
        content_node("orphan"),
    ];
    assert!(matches!(
        assemble(orphan).unwrap_err(),
        AssetImportError::InvalidContent
    ));

    let mut two_parents = content_parts();
    let mut first = content_node("first");
    first.children = vec![NodeIndex::new(3)];
    let mut second = content_node("second");
    second.children = vec![NodeIndex::new(3)];
    two_parents.nodes = vec![
        content_root(&[NodeIndex::new(1), NodeIndex::new(2)]),
        first,
        second,
        content_node("shared"),
    ];
    assert!(matches!(
        assemble(two_parents).unwrap_err(),
        AssetImportError::InvalidContent
    ));

    let mut geometry_out_of_range = content_parts();
    let mut node = content_node("node");
    node.geometry = Some(GeometryIndex::new(0));
    geometry_out_of_range.nodes = vec![content_root(&[NodeIndex::new(1)]), node];
    assert!(matches!(
        assemble(geometry_out_of_range).unwrap_err(),
        AssetImportError::InvalidContent
    ));

    let mut material_out_of_range = content_parts();
    material_out_of_range.geometries = vec![content_geometry(Some(MaterialIndex::new(0)))];
    let mut node = content_node("node");
    node.geometry = Some(GeometryIndex::new(0));
    material_out_of_range.nodes = vec![content_root(&[NodeIndex::new(1)]), node];
    assert!(matches!(
        assemble(material_out_of_range).unwrap_err(),
        AssetImportError::InvalidContent
    ));

    let mut image_out_of_range = content_parts();
    image_out_of_range.materials = vec![content_material("painted", Some(ImageIndex::new(0)))];
    image_out_of_range.geometries = vec![content_geometry(Some(MaterialIndex::new(0)))];
    let mut node = content_node("node");
    node.geometry = Some(GeometryIndex::new(0));
    image_out_of_range.nodes = vec![content_root(&[NodeIndex::new(1)]), node];
    assert!(matches!(
        assemble(image_out_of_range).unwrap_err(),
        AssetImportError::InvalidContent
    ));

    let mut child_out_of_order = content_parts();
    child_out_of_order.nodes = vec![
        content_root(&[NodeIndex::new(2), NodeIndex::new(1)]),
        content_node("first"),
        content_node("second"),
    ];
    assert!(matches!(
        assemble(child_out_of_order).unwrap_err(),
        AssetImportError::InvalidContent
    ));

    let mut valid = content_parts();
    valid.images = vec![content_image("albedo")];
    valid.materials = vec![content_material("painted", Some(ImageIndex::new(0)))];
    valid.geometries = vec![content_geometry(Some(MaterialIndex::new(0)))];
    let mut node = content_node("root");
    node.geometry = Some(GeometryIndex::new(0));
    valid.nodes = vec![content_root(&[NodeIndex::new(1)]), node];
    let content = assemble(valid).expect("the content satisfies its laws");
    assert_eq!(
        content.source(),
        &VfsPath::new("/models/content.glb").unwrap()
    );
    assert_eq!(content.root(), NodeIndex::new(0));
    assert_eq!(content.nodes().len(), 2);
    assert_eq!(content.node(NodeIndex::new(0)).name, ROOT_NAME);
    assert_eq!(content.node(NodeIndex::new(1)).name, "root");
    assert_eq!(content.geometries().len(), 1);
    assert_eq!(content.geometry(GeometryIndex::new(0)).primitives.len(), 1);
    assert_eq!(content.materials().len(), 1);
    assert_eq!(content.material(MaterialIndex::new(0)).name, "painted");
    assert_eq!(content.images().len(), 1);
    assert_eq!(content.image(ImageIndex::new(0)).name, "albedo");
}

#[test]
fn generated_names_avoid_authored_names() {
    let vfs = writable_vfs();
    let mut fixture = Fixture::new();
    let unnamed_node = fixture.unnamed_node();
    let named_node = fixture.node("model_0");
    fixture.material(json::Material::default());
    fixture.material(json::Material {
        name: Some(String::from("model_material_0")),
        ..Default::default()
    });
    fixture.unnamed_image("textures/generated.png");
    fixture.image("model_image_0", "textures/authored.png");
    fixture.scene(&[unnamed_node, named_node]);
    let path = save(&vfs, "/model.glb", fixture.glb());

    let content = import(&vfs, &path).unwrap();

    let nodes = content
        .nodes()
        .iter()
        .map(|node| node.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(nodes, vec![ROOT_NAME, "model_0_1", "model_0"]);
    let materials = content
        .materials()
        .iter()
        .map(|material| material.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(materials, vec!["model_material_0_1", "model_material_0"]);
    let images = content
        .images()
        .iter()
        .map(|image| image.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(images, vec!["model_image_0_1", "model_image_0"]);
}

fn z_up([x, y, z]: [f32; 3]) -> [f32; 3] {
    [x, -z, y]
}

fn assert_close(actual: [f32; 3], expected: [f32; 3]) {
    for axis in 0..3 {
        assert!(
            (actual[axis] - expected[axis]).abs() < 1e-5,
            "{actual:?} is not {expected:?}"
        );
    }
}

fn apply(node: &assets_pipeline::content::Node, point: [f32; 3]) -> [f32; 3] {
    let matrix = glam::Mat4::from_scale_rotation_translation(
        glam::Vec3::from_array(node.scale),
        glam::Quat::from_array(node.rotate),
        glam::Vec3::from_array(node.translate),
    );
    let point = glam::Vec3::from_array(point).extend(1.0);
    (matrix * point).truncate().to_array()
}

#[test]
fn transform_is_local_trs() {
    let vfs = writable_vfs();
    let mut fixture = Fixture::new();
    let rotation = [
        0.0, 0.0, -2.0, 0.0, 0.0, 2.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 1.0,
    ];
    let rotated = fixture.node("rotated");
    fixture.matrix(rotated, rotation);
    let child = fixture.node("child");
    fixture.translate(child, [2.0, 0.0, 0.0]);
    fixture.children(rotated, &[child]);
    let pivot = fixture.node("pivot");
    let offset = [
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 4.0, 5.0, 6.0, 1.0,
    ];
    fixture.matrix(pivot, offset);
    let turning = fixture.node("turning");
    let turn = glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    let turn_translate = [1.0, 2.0, 3.0];
    let turn_scale = [2.0, 3.0, 4.0];
    fixture.translate(turning, turn_translate);
    fixture.rotate(turning, turn.to_array());
    fixture.scale(turning, turn_scale);
    fixture.scene(&[rotated, pivot, turning]);
    let path = save(&vfs, "/model.glb", fixture.glb());

    let content = import(&vfs, &path).unwrap();

    let rotated = &content.nodes()[1];
    let child = &content.nodes()[2];
    let pivot = &content.nodes()[3];
    let turning = &content.nodes()[4];
    let source = glam::Mat4::from_cols_array(&rotation);
    for point in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
        let source_point = glam::Vec3::from_array(point).extend(1.0);
        let expected = z_up((source * source_point).truncate().to_array());
        assert_close(apply(rotated, z_up(point)), expected);
    }
    assert_close(rotated.scale, [2.0, 2.0, 2.0]);
    assert_close(pivot.translate, [4.0, -6.0, 5.0]);
    assert_close(pivot.scale, [1.0, 1.0, 1.0]);
    assert!((pivot.rotate[3].abs() - 1.0).abs() < 1e-5);
    assert_close(child.translate, [2.0, 0.0, 0.0]);
    assert_ne!(child.translate, rotated.translate);
    assert_ne!(child.rotate, rotated.rotate);
    let source = glam::Mat4::from_scale_rotation_translation(
        glam::Vec3::from_array(turn_scale),
        turn,
        glam::Vec3::from_array(turn_translate),
    );
    for point in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
        let source_point = glam::Vec3::from_array(point).extend(1.0);
        let expected = z_up((source * source_point).truncate().to_array());
        assert_close(apply(turning, z_up(point)), expected);
    }
    assert_close(turning.translate, [1.0, -3.0, 2.0]);
    assert_close(turning.scale, [2.0, 4.0, 3.0]);
    let [x, y, z, w] = turn.to_array();
    assert_close(
        [turning.rotate[0], turning.rotate[1], turning.rotate[2]],
        [x, -z, y],
    );
    assert!((turning.rotate[3] - w).abs() < 1e-5);
}

#[test]
fn converts_to_z_up() {
    let vfs = writable_vfs();
    let mut fixture = Fixture::new();
    let primitive = fixture.primitive(PrimitiveData {
        positions: &TRIANGLE,
        normals: Some(&NORMALS),
        indices: Some(&[0, 1, 2]),
        ..Default::default()
    });
    let mesh = fixture.mesh("triangle", vec![primitive]);
    let node = fixture.mesh_node("node", mesh);
    fixture.translate(node, [0.0, 2.0, 0.0]);
    fixture.scene(&[node]);
    let path = save(&vfs, "/model.glb", fixture.glb());

    let content = import(&vfs, &path).unwrap();

    let primitive = &content.geometries()[0].primitives[0];
    assert_close(primitive.positions[0], [0.0, 0.0, 1.0]);
    assert_close(primitive.normals.as_ref().unwrap()[0], [0.0, 0.0, 1.0]);
    assert_close(content.nodes()[1].translate, [0.0, 0.0, 2.0]);
    assert_eq!(primitive.positions, TRIANGLE.map(z_up).to_vec());
    assert_eq!(primitive.indices, Some(vec![0, 1, 2]));
}

#[test]
fn node_tree_is_explicit() {
    let vfs = writable_vfs();
    let mut fixture = Fixture::new();
    let mesh = fixture.triangle_mesh();
    let group = fixture.node("group");
    let empty = fixture.node("empty");
    let leaf = fixture.mesh_node("leaf", mesh);
    fixture.children(group, &[leaf]);
    fixture.scene(&[group, empty]);
    let path = save(&vfs, "/model.glb", fixture.glb());

    let content = import(&vfs, &path).unwrap();

    assert_eq!(content.root(), NodeIndex::new(0));
    assert_eq!(content.nodes().len(), 4);
    let root = content.node(content.root());
    assert_eq!(root.name, ROOT_NAME);
    assert_eq!(root.translate, [0.0; 3]);
    assert_eq!(root.rotate, [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(root.scale, [1.0; 3]);
    assert_eq!(root.geometry, None);
    assert_eq!(
        root.children,
        vec![NodeIndex::new(1), NodeIndex::new(3)],
        "the scene roots become the children of the root, in source order"
    );
    assert_eq!(content.nodes()[1].name, "group");
    assert_eq!(content.nodes()[1].children, vec![NodeIndex::new(2)]);
    assert_eq!(content.nodes()[2].name, "leaf");
    assert_eq!(content.nodes()[2].geometry, Some(GeometryIndex::new(0)));
    assert_eq!(content.nodes()[3].name, "empty");
    assert_eq!(content.nodes()[3].geometry, None);
    assert!(content.nodes()[3].children.is_empty());
    let mut reached = vec![content.root()];
    reached.extend(content.nodes().iter().flat_map(|node| node.children.iter()));
    reached.sort_unstable();
    assert_eq!(
        reached,
        vec![
            NodeIndex::new(0),
            NodeIndex::new(1),
            NodeIndex::new(2),
            NodeIndex::new(3)
        ]
    );
}

#[test]
fn an_empty_scene_imports_into_the_root_alone() {
    let vfs = writable_vfs();
    let mut fixture = Fixture::new();
    fixture.scene(&[]);
    let path = save(&vfs, "/model.glb", fixture.glb());

    let content = import(&vfs, &path).unwrap();

    assert_eq!(content.nodes().len(), 1);
    assert_eq!(content.node(content.root()).name, ROOT_NAME);
    assert!(content.node(content.root()).children.is_empty());
}

#[test]
fn a_source_node_named_for_the_root_fails_to_import() {
    let vfs = writable_vfs();
    let mut fixture = Fixture::new();
    let reserved = fixture.node(ROOT_NAME);
    let child = fixture.node("child");
    fixture.children(reserved, &[child]);
    fixture.scene(&[reserved]);
    let path = save(&vfs, "/model.glb", fixture.glb());

    assert!(matches!(
        import(&vfs, &path),
        Err(AssetImportError::InvalidContent)
    ));
}

#[test]
fn geometry_is_a_table() {
    let vfs = writable_vfs();
    let mut fixture = Fixture::new();
    let first = fixture.primitive(PrimitiveData {
        positions: &TRIANGLE,
        indices: Some(&[0, 1, 2]),
        ..Default::default()
    });
    let second = fixture.primitive(PrimitiveData {
        positions: &SHIFTED,
        indices: Some(&[0, 1, 2]),
        ..Default::default()
    });
    let mesh = fixture.mesh("pair", vec![first, second]);
    let node = fixture.mesh_node("node", mesh);
    fixture.scene(&[node]);
    let path = save(&vfs, "/model.glb", fixture.glb());

    let content = import(&vfs, &path).unwrap();

    assert_eq!(content.geometries().len(), 1);
    assert_eq!(content.geometries()[0].primitives.len(), 2);
    assert_eq!(content.nodes()[1].geometry, Some(GeometryIndex::new(0)));
    assert_close(
        content.geometries()[0].primitives[0].positions[0],
        z_up(TRIANGLE[0]),
    );
    assert_close(
        content.geometries()[0].primitives[1].positions[0],
        z_up(SHIFTED[0]),
    );
}

#[test]
fn one_geometry_two_nodes() {
    let vfs = writable_vfs();
    let mut fixture = Fixture::new();
    let mesh = fixture.triangle_mesh();
    let first = fixture.mesh_node("first", mesh);
    let second = fixture.mesh_node("second", mesh);
    fixture.translate(second, [10.0, 0.0, 0.0]);
    fixture.scene(&[first, second]);
    let path = save(&vfs, "/model.glb", fixture.glb());

    let content = import(&vfs, &path).unwrap();

    assert_eq!(content.geometries().len(), 1);
    assert_eq!(content.nodes().len(), 3);
    assert_eq!(content.nodes()[1].geometry, Some(GeometryIndex::new(0)));
    assert_eq!(content.nodes()[2].geometry, Some(GeometryIndex::new(0)));
    assert_close(content.nodes()[2].translate, [10.0, 0.0, 0.0]);
    let positions = &content.geometries()[0].primitives[0].positions;
    assert_eq!(positions.len(), TRIANGLE.len());
    for (position, source) in positions.iter().zip(TRIANGLE) {
        assert_close(*position, z_up(source));
    }
}

#[test]
fn primitive_attribute_counts() {
    let vfs = writable_vfs();

    let short_normals = single_primitive(
        &vfs,
        "short_normals",
        PrimitiveData {
            positions: &TRIANGLE,
            normals: Some(&NORMALS[..2]),
            ..Default::default()
        },
    );
    assert!(matches!(
        short_normals,
        Err(AssetImportError::UnexpectedLayout)
    ));

    let outside = single_primitive(
        &vfs,
        "outside",
        PrimitiveData {
            positions: &TRIANGLE,
            indices: Some(&[0, 1, 3]),
            ..Default::default()
        },
    );
    assert!(matches!(outside, Err(AssetImportError::OutOfBounds)));

    let partial = single_primitive(
        &vfs,
        "partial",
        PrimitiveData {
            positions: &TRIANGLE,
            indices: Some(&[0, 1]),
            ..Default::default()
        },
    );
    assert!(matches!(partial, Err(AssetImportError::UnexpectedLayout)));

    let sequential = single_primitive(
        &vfs,
        "sequential",
        PrimitiveData {
            positions: &TRIANGLE,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(sequential.geometries()[0].primitives[0].indices, None);
}

#[test]
fn sparse_accessor_positions_are_read() {
    let vfs = writable_vfs();
    let mut fixture = Fixture::new();
    let sparse = fixture.sparse_vec3(TRIANGLE.len(), &[0, 1, 2], &TRIANGLE);
    let normals = fixture.vec3(&NORMALS);
    let indices = fixture.indices(&[0, 1, 2]);
    let mut attributes = BTreeMap::new();
    attributes.insert(Checked::Valid(Semantic::Positions), sparse);
    attributes.insert(Checked::Valid(Semantic::Normals), normals);
    let primitive = json::mesh::Primitive {
        attributes,
        extensions: None,
        extras: Default::default(),
        indices: Some(indices),
        material: None,
        mode: Checked::Valid(Mode::Triangles),
        targets: None,
    };
    let mesh = fixture.mesh("sparse", vec![primitive]);
    let node = fixture.mesh_node("node", mesh);
    fixture.scene(&[node]);
    let path = save(&vfs, "/model.glb", fixture.glb());

    let content = import(&vfs, &path).unwrap();

    let positions = &content.geometries()[0].primitives[0].positions;
    assert_eq!(positions, &TRIANGLE.map(z_up));
}

#[test]
fn non_triangle_primitive_fails() {
    let vfs = writable_vfs();

    for (name, mode) in [("strip", Mode::TriangleStrip), ("fan", Mode::TriangleFan)] {
        let content = single_primitive(
            &vfs,
            name,
            PrimitiveData {
                positions: &TRIANGLE,
                indices: Some(&[0, 1, 2]),
                mode: Some(mode),
                ..Default::default()
            },
        );
        assert!(matches!(
            content.unwrap_err(),
            AssetImportError::Unsupported
        ));
    }
}

#[test]
fn missing_normals_stay_missing() {
    let vfs = writable_vfs();
    let content = single_primitive(
        &vfs,
        "no_normals",
        PrimitiveData {
            positions: &TRIANGLE,
            indices: Some(&[0, 1, 2]),
            ..Default::default()
        },
    )
    .unwrap();

    let primitive = &content.geometries()[0].primitives[0];
    assert_eq!(primitive.normals, None);
    assert_eq!(primitive.positions.len(), 3);
}

#[test]
fn uv_sets_are_carried() {
    let vfs = writable_vfs();
    let content = single_primitive(
        &vfs,
        "two_uvs",
        PrimitiveData {
            positions: &TRIANGLE,
            uvs: Some(&UVS),
            extra_uvs: Some((1, &SECOND_UVS)),
            indices: Some(&[0, 1, 2]),
            ..Default::default()
        },
    )
    .unwrap();
    let primitive = &content.geometries()[0].primitives[0];
    assert_eq!(
        primitive.uv_sets,
        vec![
            UvSet {
                set: 0,
                uvs: UVS.to_vec(),
            },
            UvSet {
                set: 1,
                uvs: SECOND_UVS.to_vec(),
            },
        ]
    );

    let second_only = single_primitive(
        &vfs,
        "second_uv_only",
        PrimitiveData {
            positions: &TRIANGLE,
            extra_uvs: Some((1, &SECOND_UVS)),
            indices: Some(&[0, 1, 2]),
            ..Default::default()
        },
    )
    .unwrap();
    let primitive = &second_only.geometries()[0].primitives[0];
    assert_eq!(
        primitive.uv_sets,
        vec![UvSet {
            set: 1,
            uvs: SECOND_UVS.to_vec(),
        }]
    );

    let bare = single_primitive(
        &vfs,
        "no_uvs",
        PrimitiveData {
            positions: &TRIANGLE,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(bare.geometries()[0].primitives[0].uv_sets.is_empty());
}

#[test]
fn uv_set_number_above_u8_fails() {
    let vfs = writable_vfs();
    let result = single_primitive(
        &vfs,
        "wide_uv_set",
        PrimitiveData {
            positions: &TRIANGLE,
            extra_uvs: Some((256, &SECOND_UVS)),
            indices: Some(&[0, 1, 2]),
            ..Default::default()
        },
    );

    assert!(matches!(result, Err(AssetImportError::Overflow)));
}

#[test]
fn tangents_are_dropped() {
    let vfs = writable_vfs();
    let content = single_primitive(
        &vfs,
        "tangents",
        PrimitiveData {
            positions: &TRIANGLE,
            normals: Some(&NORMALS),
            uvs: Some(&UVS),
            tangents: Some(&TANGENTS),
            indices: Some(&[0, 1, 2]),
            ..Default::default()
        },
    )
    .unwrap();

    assert_eq!(
        content.geometries()[0].primitives[0],
        assets_pipeline::content::Primitive {
            material: None,
            positions: TRIANGLE.map(z_up).to_vec(),
            normals: Some(NORMALS.map(z_up).to_vec()),
            uv_sets: vec![UvSet {
                set: 0,
                uvs: UVS.to_vec(),
            }],
            indices: Some(vec![0, 1, 2]),
        }
    );
}

#[test]
fn skins_and_animations_are_ignored() {
    let vfs = writable_vfs();
    let expected = assets_pipeline::content::Primitive {
        material: None,
        positions: TRIANGLE.map(z_up).to_vec(),
        normals: Some(NORMALS.map(z_up).to_vec()),
        uv_sets: Vec::new(),
        indices: Some(vec![0, 1, 2]),
    };

    let mut fixture = Fixture::new();
    let primitive = fixture.primitive(PrimitiveData {
        positions: &TRIANGLE,
        normals: Some(&NORMALS),
        indices: Some(&[0, 1, 2]),
        ..Default::default()
    });
    let mesh = fixture.mesh("skinned", vec![primitive]);
    let joint = fixture.node("joint");
    let skin = fixture.skin(&[joint]);
    let node = fixture.skin_node("node", mesh, skin);
    fixture.scene(&[node]);
    let path = save(&vfs, "/skinned.glb", fixture.glb());
    let skinned = import(&vfs, &path).unwrap();

    let mut fixture = Fixture::new();
    let primitive = fixture.primitive(PrimitiveData {
        positions: &TRIANGLE,
        normals: Some(&NORMALS),
        indices: Some(&[0, 1, 2]),
        morph: Some(&SHIFTED),
        ..Default::default()
    });
    let mesh = fixture.mesh("morphed", vec![primitive]);
    let node = fixture.mesh_node("node", mesh);
    fixture.scene(&[node]);
    let path = save(&vfs, "/morphed.glb", fixture.glb());
    let morphed = import(&vfs, &path).unwrap();

    let mut fixture = Fixture::new();
    let mesh = fixture.triangle_mesh();
    let node = fixture.mesh_node("node", mesh);
    fixture.animation(node);
    fixture.scene(&[node]);
    let path = save(&vfs, "/animated.glb", fixture.glb());
    let animated = import(&vfs, &path).unwrap();

    for content in [&skinned, &morphed, &animated] {
        assert_eq!(content.geometries().len(), 1);
        assert_eq!(content.geometries()[0].primitives, vec![expected.clone()]);
        assert_eq!(content.nodes().len(), 2);
        assert_eq!(content.nodes()[1].name, "node");
        assert_eq!(content.nodes()[1].geometry, Some(GeometryIndex::new(0)));
        assert!(content.materials().is_empty());
        assert!(content.images().is_empty());
    }
    assert_eq!(skinned.geometries(), morphed.geometries());
    assert_eq!(morphed.geometries(), animated.geometries());
    assert_eq!(skinned.nodes(), morphed.nodes());
    assert_eq!(morphed.nodes(), animated.nodes());
}

#[test]
fn materials_are_the_source_table() {
    let vfs = writable_vfs();
    let mut fixture = Fixture::new();
    fixture.material(json::Material {
        name: Some(String::from("first")),
        ..Default::default()
    });
    let second = fixture.material(json::Material {
        name: Some(String::from("second")),
        ..Default::default()
    });
    let textured = fixture.primitive(PrimitiveData {
        positions: &TRIANGLE,
        indices: Some(&[0, 1, 2]),
        material: Some(second),
        ..Default::default()
    });
    let bare = fixture.primitive(PrimitiveData {
        positions: &SHIFTED,
        indices: Some(&[0, 1, 2]),
        ..Default::default()
    });
    let mesh = fixture.mesh("mesh", vec![textured, bare]);
    let node = fixture.mesh_node("node", mesh);
    fixture.scene(&[node]);
    let path = save(&vfs, "/model.glb", fixture.glb());

    let content = import(&vfs, &path).unwrap();

    let names = content
        .materials()
        .iter()
        .map(|material| material.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(names, vec!["first", "second"]);
    assert_eq!(
        content.geometries()[0].primitives[0].material,
        Some(MaterialIndex::new(1))
    );
    assert_eq!(content.geometries()[0].primitives[1].material, None);
}

#[test]
fn material_fields_round_trip() {
    let vfs = writable_vfs();
    let mut fixture = Fixture::new();
    let base_color_image = fixture.image("base_color", "textures/base_color.png");
    let metallic_roughness_image =
        fixture.image("metallic_roughness", "textures/metallic_roughness.png");
    let normal_image = fixture.image("normal", "textures/normal.png");
    let occlusion_image = fixture.image("occlusion", "textures/occlusion.png");
    let emissive_image = fixture.image("emissive", "textures/emissive.png");
    let base_color_texture = fixture.texture(base_color_image);
    let metallic_roughness_texture = fixture.texture(metallic_roughness_image);
    let normal_texture = fixture.texture(normal_image);
    let occlusion_texture = fixture.texture(occlusion_image);
    let emissive_texture = fixture.texture(emissive_image);
    fixture.material(json::Material {
        name: Some(String::from("full")),
        alpha_cutoff: Some(json::material::AlphaCutoff(0.25)),
        alpha_mode: Checked::Valid(json::material::AlphaMode::Blend),
        double_sided: true,
        emissive_factor: json::material::EmissiveFactor([0.5, 0.6, 0.7]),
        emissive_texture: Some(texture_info(emissive_texture)),
        extensions: Some(json::extensions::material::Material {
            emissive_strength: Some(json::extensions::material::EmissiveStrength {
                emissive_strength: json::extensions::material::EmissiveStrengthFactor(3.5),
            }),
            ..Default::default()
        }),
        normal_texture: Some(json::material::NormalTexture {
            index: normal_texture,
            scale: 0.5,
            tex_coord: 1,
            extensions: None,
            extras: Default::default(),
        }),
        occlusion_texture: Some(json::material::OcclusionTexture {
            index: occlusion_texture,
            strength: json::material::StrengthFactor(0.125),
            tex_coord: 2,
            extensions: None,
            extras: Default::default(),
        }),
        pbr_metallic_roughness: json::material::PbrMetallicRoughness {
            base_color_factor: json::material::PbrBaseColorFactor([0.1, 0.2, 0.3, 0.4]),
            base_color_texture: Some(texture_info(base_color_texture)),
            metallic_factor: json::material::StrengthFactor(0.25),
            roughness_factor: json::material::StrengthFactor(0.75),
            metallic_roughness_texture: Some(texture_info(metallic_roughness_texture)),
            ..Default::default()
        },
        ..Default::default()
    });
    let node = fixture.node("node");
    fixture.scene(&[node]);
    let path = save(&vfs, "/model.glb", fixture.glb());

    let content = import(&vfs, &path).unwrap();

    assert_eq!(
        content.materials().to_vec(),
        vec![assets_pipeline::content::Material {
            name: String::from("full"),
            base_color: [0.1, 0.2, 0.3, 0.4],
            metallic: 0.25,
            roughness: 0.75,
            emissive_color: [0.5, 0.6, 0.7],
            emissive_power: 3.5,
            base_color_map: Some(ImageIndex::new(0)),
            metallic_roughness_map: Some(ImageIndex::new(1)),
            normal_map: Some(ImageIndex::new(2)),
            occlusion_map: Some(ImageIndex::new(3)),
            emissive_map: Some(ImageIndex::new(4)),
        }]
    );
}

#[test]
fn images_are_carried() {
    let vfs = writable_vfs();
    let mut fixture = Fixture::new();
    let embedded = fixture.image_view("embedded", "image/png", &[0x89, b'P', b'N', b'G']);
    fixture.image("file", "textures/wood.png");
    fixture.image("data", "data:image/png;base64,AAAA");
    let texture = fixture.texture(embedded);
    let material = fixture.material(json::Material {
        name: Some(String::from("material")),
        pbr_metallic_roughness: json::material::PbrMetallicRoughness {
            base_color_texture: Some(texture_info(texture)),
            ..Default::default()
        },
        ..Default::default()
    });
    let primitive = fixture.primitive(PrimitiveData {
        positions: &TRIANGLE,
        indices: Some(&[0, 1, 2]),
        material: Some(material),
        ..Default::default()
    });
    let mesh = fixture.mesh("mesh", vec![primitive]);
    let node = fixture.mesh_node("node", mesh);
    fixture.scene(&[node]);
    let path = save(&vfs, "/model.glb", fixture.glb());

    let content = import(&vfs, &path).unwrap();

    assert_eq!(content.images().len(), 3);
    assert_eq!(content.images()[0].name, "embedded");
    assert_eq!(
        content.images()[0].data,
        ImageData::Embedded(vec![0x89, b'P', b'N', b'G'])
    );
    assert_eq!(content.images()[1].name, "file");
    assert_eq!(
        content.images()[1].data,
        ImageData::File(VfsPath::new("/textures/wood.png").unwrap())
    );
    assert_eq!(content.images()[2].name, "data");
    assert_eq!(content.images()[2].data, ImageData::Embedded(vec![0, 0, 0]));
    assert_eq!(
        content.materials()[0].base_color_map,
        Some(ImageIndex::new(0))
    );
}

#[test]
fn failure_produces_no_content() {
    let vfs = writable_vfs();
    let result: Result<GeometryContent, AssetImportError> = single_primitive(
        &vfs,
        "strip",
        PrimitiveData {
            positions: &TRIANGLE,
            indices: Some(&[0, 1, 2]),
            mode: Some(Mode::TriangleStrip),
            ..Default::default()
        },
    );

    let error = result.unwrap_err();
    assert!(matches!(error, AssetImportError::Unsupported));
}

#[test]
fn missing_buffer_fails() {
    let vfs = writable_vfs();
    let mut fixture = Fixture::external("geometry.bin");
    let mesh = fixture.triangle_mesh();
    let node = fixture.mesh_node("node", mesh);
    fixture.scene(&[node]);
    let path = save(&vfs, "/model.glb", fixture.glb());

    let error = import(&vfs, &path).unwrap_err();

    assert!(matches!(error, AssetImportError::MissingData));
}

#[test]
fn external_buffer_is_read_through_the_vfs() {
    let vfs = writable_vfs();
    let mut external = Fixture::external("geometry.bin");
    let mesh = external.triangle_mesh();
    let node = external.mesh_node("node", mesh);
    external.scene(&[node]);
    let bin = external.bin.clone();
    let external_path = save(&vfs, "/models/external.glb", external.glb());
    save(&vfs, "/models/geometry.bin", bin);

    let mut embedded = Fixture::new();
    let mesh = embedded.triangle_mesh();
    let node = embedded.mesh_node("node", mesh);
    embedded.scene(&[node]);
    let embedded_path = save(&vfs, "/models/embedded.glb", embedded.glb());

    let external = import(&vfs, &external_path).unwrap();
    let embedded = import(&vfs, &embedded_path).unwrap();

    assert_eq!(external.geometries(), embedded.geometries());
    assert_eq!(external.geometries().len(), 1);
}

#[test]
fn data_uri_buffer_is_read_through_the_resolver() {
    let vfs = writable_vfs();
    let mut inline = Fixture::new();
    let mesh = inline.triangle_mesh();
    let node = inline.mesh_node("node", mesh);
    inline.scene(&[node]);
    let encoded = base64::encode(&inline.bin);
    inline.external = Some(format!("data:application/octet-stream;base64,{encoded}"));
    let inline_path = save(&vfs, "/models/inline.gltf", inline.gltf());

    let mut embedded = Fixture::new();
    let mesh = embedded.triangle_mesh();
    let node = embedded.mesh_node("node", mesh);
    embedded.scene(&[node]);
    let embedded_path = save(&vfs, "/models/embedded.glb", embedded.glb());

    let inline = import(&vfs, &inline_path).unwrap();
    let embedded = import(&vfs, &embedded_path).unwrap();

    assert_eq!(inline.geometries(), embedded.geometries());
    assert_eq!(inline.geometries().len(), 1);
}

#[test]
fn import_is_deterministic() {
    let vfs = writable_vfs();
    let mut fixture = Fixture::new();
    let primitive = fixture.primitive(PrimitiveData {
        positions: &TRIANGLE,
        normals: Some(&NORMALS),
        uvs: Some(&UVS),
        indices: Some(&[0, 1, 2]),
        ..Default::default()
    });
    let mesh = fixture.mesh("mesh", vec![primitive]);
    let first = fixture.mesh_node("first", mesh);
    let second = fixture.mesh_node("second", mesh);
    fixture.translate(second, [3.0, 0.0, 0.0]);
    fixture.scene(&[first, second]);
    let path = save(&vfs, "/model.glb", fixture.glb());

    let first = import(&vfs, &path).unwrap();
    let second = import(&vfs, &path).unwrap();

    assert_eq!(first, second);
}

#[test]
fn a_source_outside_the_vfs_fails_import() {
    let vfs = writable_vfs();
    let path = VfsPath::new("/models/missing.glb").unwrap();

    assert!(matches!(
        import(&vfs, &path),
        Err(AssetImportError::Io(ref error)) if error.kind() == std::io::ErrorKind::NotFound
    ));
}

#[test]
fn bytes_that_are_not_a_glb_fail_import() {
    let vfs = writable_vfs();
    let path = save(&vfs, "/models/broken.glb", b"not a glb".to_vec());

    assert!(matches!(
        import(&vfs, &path),
        Err(AssetImportError::Unreadable)
    ));
}

#[test]
fn a_source_path_with_an_invalid_byte_fails_import() {
    let vfs = writable_vfs();
    let mut fixture = Fixture::new();
    fixture.image("albedo", "textures/Albedo.png");
    let node = fixture.node("node");
    fixture.scene(&[node]);
    let path = save(&vfs, "/model.glb", fixture.glb());

    assert!(matches!(
        import(&vfs, &path),
        Err(AssetImportError::Path(PathError::InvalidByte))
    ));
}
