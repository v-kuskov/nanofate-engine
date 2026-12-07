//! One root of the content forest to one model.

use assets::{
    DetailRecord, DetailWriter, GeometryAssetBuilder, MeshBoundsAsset, MeshRecord, ModelRecord,
    ModelWriter, NodeAsset, NodeAssetTransform, Threshold,
};

use super::{GeometryImportSettings, mesh};
use crate::{
    Rejection,
    content::{Content, Geometry, Primitive},
};

const NO_COLLIDERS: &[(u32, u32)] = &[];

/// Returns the name the model of `root` carries.
pub(super) fn model_name(content: &Content, root: u32) -> &str {
    let node = &content.nodes[root as usize];
    node.name.as_str()
}

pub(super) fn push(
    builder: &mut GeometryAssetBuilder,
    content: &Content,
    root: u32,
    default_material: Option<u32>,
    settings: &GeometryImportSettings,
) -> Result<(), Rejection> {
    let mut walk = Walk {
        content,
        nodes: Vec::new(),
        node_meshes: Vec::new(),
        meshes: Vec::new(),
    };
    let root_node = walk.node(root)?;
    let model = Model {
        name: walk.nodes[root_node as usize].name.clone(),
        roots: vec![root_node],
        nodes: walk.nodes,
        node_meshes: walk.node_meshes,
        meshes: walk.meshes,
    };
    let links = node_links(&model.nodes);
    let transformations = model
        .nodes
        .iter()
        .map(|node| node.transform)
        .collect::<Vec<_>>();
    let node_names = model
        .nodes
        .iter()
        .map(|node| node.name.clone())
        .collect::<Vec<_>>();
    let mut writer = builder.push_model(ModelRecord {
        name: &model.name,
        roots: &model.roots,
        nodes: &links,
        transformations: &transformations,
        node_names: &node_names,
        node_meshes: &model.node_meshes,
        node_colliders: NO_COLLIDERS,
    });
    for mesh in &model.meshes {
        push_mesh(&mut writer, content, mesh, default_material, settings)?;
    }
    Ok(())
}

struct Model {
    name: String,
    roots: Vec<u32>,
    nodes: Vec<EmittedNode>,
    node_meshes: Vec<(u32, u32)>,
    meshes: Vec<Mesh>,
}

struct EmittedNode {
    name: String,
    transform: NodeAssetTransform,
    children: Vec<u32>,
}

struct Mesh {
    name: String,
    levels: Vec<(Threshold, u32)>,
}

struct Walk<'a> {
    content: &'a Content,
    nodes: Vec<EmittedNode>,
    node_meshes: Vec<(u32, u32)>,
    meshes: Vec<Mesh>,
}

impl Walk<'_> {
    fn node(&mut self, node: u32) -> Result<u32, Rejection> {
        let entry = &self.content.nodes[node as usize];
        let index = index_of(self.nodes.len())?;
        self.nodes.push(EmittedNode {
            name: entry.name.clone(),
            transform: NodeAssetTransform {
                translate: entry.translate,
                rotate: entry.rotate,
                scale: entry.scale,
            },
            children: Vec::new(),
        });
        let mut children = Vec::with_capacity(entry.children.len());
        for &child in &entry.children {
            children.push(self.node(child)?);
        }
        self.nodes[index as usize].children = children;
        if let Some(geometry) = entry.geometry {
            let mesh = self.mesh(&entry.name, vec![(Threshold::ZERO, geometry)])?;
            self.node_meshes.push((index, mesh));
        }
        Ok(index)
    }

    fn mesh(&mut self, name: &str, levels: Vec<(Threshold, u32)>) -> Result<u32, Rejection> {
        if self.meshes.iter().any(|mesh| mesh.name == name) {
            return Err(Rejection::DuplicateMeshName {
                mesh: name.to_owned(),
            });
        }
        let index = index_of(self.meshes.len())?;
        self.meshes.push(Mesh {
            name: name.to_owned(),
            levels,
        });
        Ok(index)
    }
}

fn node_links(nodes: &[EmittedNode]) -> Vec<NodeAsset> {
    let mut links = vec![
        NodeAsset {
            next_sibling: NodeAsset::NONE,
            first_child: NodeAsset::NONE,
        };
        nodes.len()
    ];
    for (position, node) in nodes.iter().enumerate() {
        if let Some(&first) = node.children.first() {
            links[position].first_child = first;
        }
        for pair in node.children.windows(2) {
            links[pair[0] as usize].next_sibling = pair[1];
        }
    }
    links
}

fn push_mesh(
    model: &mut ModelWriter<'_>,
    content: &Content,
    mesh: &Mesh,
    default_material: Option<u32>,
    settings: &GeometryImportSettings,
) -> Result<(), Rejection> {
    let levels = mesh
        .levels
        .iter()
        .map(|(_, geometry)| &content.geometries[*geometry as usize])
        .collect::<Vec<&Geometry>>();
    let bounds = mesh::bounds(&levels);
    let mut writer = model.push_mesh(MeshRecord {
        name: &mesh.name,
        bounds,
    });
    for (position, (threshold, geometry)) in mesh.levels.iter().enumerate() {
        let geometry = &content.geometries[*geometry as usize];
        let is_last = position + 1 == mesh.levels.len();
        let mut detail = writer.push_detail(DetailRecord {
            threshold: *threshold,
        });
        if !mesh::has_surface(&geometry.primitives) {
            if !is_last {
                return Err(Rejection::EmptyDetailLevel {
                    mesh: mesh.name.clone(),
                    threshold: threshold.get(),
                });
            }
            continue;
        }
        push_lod(
            &mut detail,
            &geometry.primitives,
            bounds,
            default_material,
            settings,
        )?;
    }
    Ok(())
}

fn push_lod(
    detail: &mut DetailWriter<'_>,
    primitives: &[Primitive],
    bounds: MeshBoundsAsset,
    default_material: Option<u32>,
    settings: &GeometryImportSettings,
) -> Result<(), Rejection> {
    let (position_scale, uv_scale) = mesh::scales(primitives)?;
    let mut lod = detail.push_lod(position_scale, uv_scale);
    let mut ordered = primitives.iter().collect::<Vec<_>>();
    ordered.sort_by_key(|primitive| material_index(primitive, default_material));
    for primitive in ordered {
        if mesh::has_surface_triangle(primitive) {
            mesh::push_primitive(
                &mut lod,
                primitive,
                material_index(primitive, default_material),
                position_scale,
                uv_scale,
                bounds,
                settings,
            )?;
        }
    }
    if lod.is_empty() {
        return Err(Rejection::DetailWithoutTriangles);
    }
    Ok(())
}

fn material_index(primitive: &Primitive, default: Option<u32>) -> u32 {
    primitive.material.unwrap_or_else(|| {
        default.expect("a primitive without a material draws with the default material")
    })
}

fn index_of(value: usize) -> Result<u32, Rejection> {
    u32::try_from(value).map_err(|_| Rejection::IndexOverflow)
}
