//! One root of the content forest to one model.

use assets::{
    DetailRecord, DetailWriter, GeometryAssetBuilder, MeshBoundsAsset, MeshRecord, ModelRecord,
    ModelWriter, NodeAsset, NodeAssetTransform, Threshold,
};

use super::{GeometryImportSettings, collision, detail, mesh};
use crate::{
    Rejection,
    content::{Content, Geometry, Node, Primitive},
};

/// Returns the name the model of `root` carries.
pub(super) fn model_name(content: &Content, root: u32) -> &str {
    let node = &content.nodes[root as usize];
    match node.geometry {
        Some(_) if !collision::is_collision(&node.name) => detail::split(&node.name).0,
        _ => node.name.as_str(),
    }
}

pub(super) fn push(
    builder: &mut GeometryAssetBuilder,
    content: &Content,
    root: u32,
    default_material: Option<u32>,
    settings: &GeometryImportSettings,
) -> Result<(), Rejection> {
    collision::validate_root(content, root)?;
    let mut walk = Walk {
        content,
        nodes: Vec::new(),
        node_meshes: Vec::new(),
        node_colliders: Vec::new(),
        meshes: Vec::new(),
        colliders: Vec::new(),
        chains: Vec::new(),
    };
    let root_node = walk.emit(root, &root_group(content, root))?;
    let model = Model {
        name: walk.nodes[root_node as usize].name.clone(),
        roots: vec![root_node],
        nodes: walk.nodes,
        node_meshes: walk.node_meshes,
        node_colliders: walk.node_colliders,
        meshes: walk.meshes,
        colliders: walk.colliders,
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
        node_colliders: &model.node_colliders,
    });
    for mesh in &model.meshes {
        push_mesh(&mut writer, content, mesh, default_material, settings)?;
    }
    for geometry in &model.colliders {
        collision::push(&mut writer, content, *geometry)?;
    }
    Ok(())
}

struct Model {
    name: String,
    roots: Vec<u32>,
    nodes: Vec<EmittedNode>,
    node_meshes: Vec<(u32, u32)>,
    node_colliders: Vec<(u32, u32)>,
    meshes: Vec<Mesh>,
    colliders: Vec<u32>,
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

#[derive(PartialEq, Eq)]
struct LevelKey {
    threshold: Threshold,
    geometry: u32,
    materials: Vec<Option<u32>>,
}

#[derive(PartialEq, Eq)]
struct ChainKey(Vec<LevelKey>);

struct DetailGroup {
    key: Option<String>,
    owner: u32,
    levels: Vec<(Threshold, u32)>,
}

struct Walk<'a> {
    content: &'a Content,
    nodes: Vec<EmittedNode>,
    node_meshes: Vec<(u32, u32)>,
    node_colliders: Vec<(u32, u32)>,
    meshes: Vec<Mesh>,
    colliders: Vec<u32>,
    chains: Vec<(ChainKey, u32)>,
}

impl Walk<'_> {
    fn emit(&mut self, node: u32, group: &DetailGroup) -> Result<u32, Rejection> {
        let content = self.content;
        let entry = &content.nodes[node as usize];
        let index = index_of(self.nodes.len())?;
        let collision = collision::is_collision(&entry.name);
        let collision_geometry = collision
            .then(|| collision::geometry_of(content, node))
            .transpose()?;
        let name = match entry.geometry {
            Some(_) if !collision => detail::split(&entry.name).0.to_owned(),
            _ => entry.name.clone(),
        };
        self.nodes.push(EmittedNode {
            name: name.clone(),
            transform: NodeAssetTransform {
                translate: entry.translate,
                rotate: entry.rotate,
                scale: entry.scale,
            },
            children: Vec::new(),
        });
        let groups = group_children(content, &entry.children)?;
        let mut children = Vec::with_capacity(entry.children.len());
        for &child in &entry.children {
            if let Some(group) = groups.iter().find(|group| group.owner == child) {
                children.push(self.emit(child, group)?);
            }
        }
        self.nodes[index as usize].children = children;
        match collision_geometry {
            Some(geometry) => {
                let group = self.intern_collider(geometry)?;
                self.node_colliders.push((index, group));
            }
            None if entry.geometry.is_some() => {
                let mesh = self.intern_mesh(&name, &group.levels)?;
                self.node_meshes.push((index, mesh));
            }
            None => {}
        }
        Ok(index)
    }

    fn intern_collider(&mut self, geometry: u32) -> Result<u32, Rejection> {
        if let Some(position) = self
            .colliders
            .iter()
            .position(|candidate| *candidate == geometry)
        {
            return index_of(position);
        }
        let index = index_of(self.colliders.len())?;
        self.colliders.push(geometry);
        Ok(index)
    }

    fn intern_mesh(&mut self, name: &str, levels: &[(Threshold, u32)]) -> Result<u32, Rejection> {
        let key = ChainKey(
            levels
                .iter()
                .map(|&(threshold, node)| level_key(self.content, threshold, node))
                .collect(),
        );
        if let Some((_, mesh)) = self.chains.iter().find(|(candidate, _)| *candidate == key) {
            return Ok(*mesh);
        }
        if self.meshes.iter().any(|mesh| mesh.name == name) {
            return Err(Rejection::DuplicateMeshName {
                mesh: name.to_owned(),
            });
        }
        let index = index_of(self.meshes.len())?;
        self.meshes.push(Mesh {
            name: name.to_owned(),
            levels: levels.to_vec(),
        });
        self.chains.push((key, index));
        Ok(index)
    }
}

fn level_key(content: &Content, threshold: Threshold, node: u32) -> LevelKey {
    let geometry = level_geometry(content, node);
    LevelKey {
        threshold,
        geometry: content.nodes[node as usize]
            .geometry
            .expect("a detail level names a node with a geometry"),
        materials: geometry
            .primitives
            .iter()
            .map(|primitive| primitive.material)
            .collect(),
    }
}

fn level_geometry(content: &Content, node: u32) -> &Geometry {
    let geometry = content.nodes[node as usize]
        .geometry
        .expect("a detail level names a node with a geometry");
    &content.geometries[geometry as usize]
}

fn root_group(content: &Content, root: u32) -> DetailGroup {
    let node = &content.nodes[root as usize];
    let levels = match node.geometry {
        Some(_) if !collision::is_collision(&node.name) => {
            vec![(detail::split(&node.name).1, root)]
        }
        _ => Vec::new(),
    };
    DetailGroup {
        key: None,
        owner: root,
        levels,
    }
}

fn group_children(content: &Content, children: &[u32]) -> Result<Vec<DetailGroup>, Rejection> {
    let mut groups: Vec<DetailGroup> = Vec::new();
    for &child in children {
        let node = &content.nodes[child as usize];
        match node.geometry {
            Some(_) if !collision::is_collision(&node.name) => {
                let (base, threshold) = detail::split(&node.name);
                match groups
                    .iter_mut()
                    .find(|group| group.key.as_deref() == Some(base))
                {
                    Some(group) => group.levels.push((threshold, child)),
                    None => groups.push(DetailGroup {
                        key: Some(base.to_owned()),
                        owner: child,
                        levels: vec![(threshold, child)],
                    }),
                }
            }
            _ => groups.push(DetailGroup {
                key: None,
                owner: child,
                levels: Vec::new(),
            }),
        }
    }

    for group in &mut groups {
        if group.levels.len() < 2 {
            continue;
        }
        let key = group.key.clone().unwrap_or_default();
        for (position, &(threshold, _)) in group.levels.iter().enumerate() {
            if group.levels[position + 1..]
                .iter()
                .any(|&(other, _)| other == threshold)
            {
                return Err(Rejection::DuplicateDetailThreshold {
                    mesh: key.clone(),
                    threshold: threshold.get(),
                });
            }
        }
        group.levels.sort_by_key(|level| std::cmp::Reverse(level.0));
        group.owner = group.levels[0].1;
        for &(_, folded) in &group.levels[1..] {
            let node = &content.nodes[folded as usize];
            if !same_transform(node, &content.nodes[group.owner as usize]) {
                return Err(Rejection::DetailTransformMismatch {
                    object: node.name.clone(),
                    mesh: key.clone(),
                });
            }
            if !node.children.is_empty() {
                return Err(Rejection::DetailHasChildren {
                    object: node.name.clone(),
                });
            }
        }
    }
    Ok(groups)
}

fn same_transform(node: &Node, owner: &Node) -> bool {
    node.translate == owner.translate && node.rotate == owner.rotate && node.scale == owner.scale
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
        .map(|&(_, node)| level_geometry(content, node))
        .collect::<Vec<&Geometry>>();
    let bounds = mesh::bounds(&levels);
    let mut writer = model.push_mesh(MeshRecord {
        name: &mesh.name,
        bounds,
    });
    for (position, &(threshold, node)) in mesh.levels.iter().enumerate() {
        let geometry = level_geometry(content, node);
        let is_last = position + 1 == mesh.levels.len();
        let mut detail = writer.push_detail(DetailRecord { threshold });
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
