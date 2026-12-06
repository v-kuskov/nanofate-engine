use assets::Threshold;
use gltf::Node;

use crate::{AssetImportError, Rejection};

use super::{
    ColliderContent, DetailContent, Materials, MeshContent, ModelContent, NodeContent, RawNode,
    collision::{collision_hulls, is_collision, validate_collision_objects},
    content_index,
    detail::detail_name,
    primitives::read_primitives,
    transform::{node_transform, same_transform},
};

pub(super) fn build_model(
    stem: &str,
    root_index: usize,
    root: Node<'_>,
    buffers: &[Vec<u8>],
    materials: &mut Materials,
) -> Result<ModelContent, AssetImportError> {
    let mut raw = Vec::new();
    collect_nodes(&mut raw, root)?;
    validate_collision_objects(&raw)?;
    let mut builder = ModelBuilder {
        buffers,
        materials,
        nodes: Vec::new(),
        node_meshes: Vec::new(),
        node_colliders: Vec::new(),
        meshes: Vec::new(),
        colliders: Vec::new(),
        collider_meshes: Vec::new(),
        chains: Vec::new(),
    };
    let root_node = builder.emit(&raw, &root_group(&raw))?;
    let name = match builder.nodes[0].name.is_empty() {
        true => format!("{stem}_{root_index}"),
        false => builder.nodes[0].name.clone(),
    };
    Ok(ModelContent {
        name,
        roots: vec![root_node],
        nodes: builder.nodes,
        node_meshes: builder.node_meshes,
        node_colliders: builder.node_colliders,
        meshes: builder.meshes,
        colliders: builder.colliders,
    })
}

#[derive(PartialEq, Eq)]
struct LevelKey {
    threshold: Threshold,
    mesh: usize,
    materials: Vec<Option<usize>>,
}

#[derive(PartialEq, Eq)]
struct ChainKey(Vec<LevelKey>);

struct DetailGroup {
    key: Option<String>,
    owner: usize,
    levels: Vec<(Threshold, usize)>,
}

struct ModelBuilder<'a> {
    buffers: &'a [Vec<u8>],
    materials: &'a mut Materials,
    nodes: Vec<NodeContent>,
    node_meshes: Vec<(u32, u32)>,
    node_colliders: Vec<(u32, u32)>,
    meshes: Vec<MeshContent>,
    colliders: Vec<ColliderContent>,
    collider_meshes: Vec<(usize, u32)>,
    chains: Vec<(ChainKey, u32)>,
}

impl ModelBuilder<'_> {
    fn emit_children(
        &mut self,
        raw: &[RawNode<'_>],
        children: &[usize],
    ) -> Result<Vec<u32>, AssetImportError> {
        let groups = group_children(raw, children)?;
        let mut emitted = Vec::with_capacity(children.len());
        for &child in children {
            if is_collision(&raw[child].name) {
                emitted.push(self.emit_collider(raw, child)?);
            } else if let Some(group) = groups.iter().find(|group| group.owner == child) {
                emitted.push(self.emit(raw, group)?);
            }
        }
        Ok(emitted)
    }

    fn emit_collider(&mut self, raw: &[RawNode<'_>], node: usize) -> Result<u32, AssetImportError> {
        let entry = &raw[node];
        let index = content_index(self.nodes.len())?;
        self.nodes.push(NodeContent {
            name: entry.name.clone(),
            transform: entry.transform,
            children: Vec::new(),
        });
        let mesh = entry
            .mesh
            .as_ref()
            .ok_or_else(|| Rejection::CollisionWithoutMesh {
                object: entry.name.clone(),
            })?;
        let source = mesh.index();
        if let Some((_, collider)) = self
            .collider_meshes
            .iter()
            .find(|(candidate, _)| *candidate == source)
        {
            self.node_colliders.push((index, *collider));
            return Ok(index);
        }
        let collider = content_index(self.colliders.len())?;
        self.colliders.push(ColliderContent {
            hulls: collision_hulls(mesh, self.buffers, &entry.name)?,
        });
        self.collider_meshes.push((source, collider));
        self.node_colliders.push((index, collider));
        Ok(index)
    }

    fn emit(&mut self, raw: &[RawNode<'_>], group: &DetailGroup) -> Result<u32, AssetImportError> {
        let node = &raw[group.owner];
        let index = content_index(self.nodes.len())?;
        let name = match node.mesh {
            Some(_) => detail_name(&node.name).0,
            None => node.name.as_str(),
        };
        self.nodes.push(NodeContent {
            name: name.to_owned(),
            transform: node.transform,
            children: Vec::new(),
        });
        let children = self.emit_children(raw, &node.children)?;
        self.nodes[index as usize].children = children;
        if node.mesh.is_some() {
            let mesh = self.intern_mesh(raw, name, &group.levels)?;
            self.node_meshes.push((index, mesh));
        }
        Ok(index)
    }

    fn intern_mesh(
        &mut self,
        raw: &[RawNode<'_>],
        name: &str,
        levels: &[(Threshold, usize)],
    ) -> Result<u32, AssetImportError> {
        let key = ChainKey(
            levels
                .iter()
                .map(|&(threshold, node)| level_key(raw, threshold, node))
                .collect(),
        );
        if let Some((_, mesh)) = self.chains.iter().find(|(candidate, _)| *candidate == key) {
            return Ok(*mesh);
        }
        if self.meshes.iter().any(|mesh| mesh.name == name) {
            return Err(Rejection::DuplicateMeshName {
                mesh: name.to_owned(),
            }
            .into());
        }
        let index = content_index(self.meshes.len())?;
        let mut details = Vec::with_capacity(levels.len());
        for &(threshold, node) in levels {
            let mesh = raw[node]
                .mesh
                .as_ref()
                .expect("a detail level names a node with a mesh");
            let primitives = read_primitives(mesh, self.buffers, self.materials)?;
            details.push(DetailContent {
                threshold,
                primitives: (!primitives.is_empty()).then_some(primitives),
            });
        }
        let last = details.len().saturating_sub(1);
        for (position, detail) in details.iter().enumerate() {
            if detail.primitives.is_none() && position != last {
                return Err(Rejection::EmptyDetailLevel {
                    mesh: name.to_owned(),
                    threshold: levels[position].0.get(),
                }
                .into());
            }
        }
        self.meshes.push(MeshContent {
            name: name.to_owned(),
            details,
        });
        self.chains.push((key, index));
        Ok(index)
    }
}

fn level_key(raw: &[RawNode<'_>], threshold: Threshold, node: usize) -> LevelKey {
    let mesh = raw[node]
        .mesh
        .as_ref()
        .expect("a detail level names a node with a mesh");
    LevelKey {
        threshold,
        mesh: mesh.index(),
        materials: mesh
            .primitives()
            .map(|primitive| primitive.material().index())
            .collect(),
    }
}

fn collect_nodes<'a>(
    raw: &mut Vec<RawNode<'a>>,
    node: Node<'a>,
) -> Result<usize, AssetImportError> {
    let index = raw.len();
    let transform = node_transform(&node)?;
    let name = node.name().unwrap_or_default().to_owned();
    let mesh = node.mesh();
    raw.push(RawNode {
        name,
        transform,
        mesh,
        children: Vec::new(),
    });
    let mut children = Vec::new();
    for child in node.children() {
        children.push(collect_nodes(raw, child)?);
    }
    raw[index].children = children;
    Ok(index)
}

fn root_group(raw: &[RawNode<'_>]) -> DetailGroup {
    let levels = match raw[0].mesh {
        Some(_) => vec![(detail_name(&raw[0].name).1, 0)],
        None => Vec::new(),
    };
    DetailGroup {
        key: None,
        owner: 0,
        levels,
    }
}

fn group_children(
    raw: &[RawNode<'_>],
    children: &[usize],
) -> Result<Vec<DetailGroup>, AssetImportError> {
    let mut groups: Vec<DetailGroup> = Vec::new();
    for &child in children {
        let node = &raw[child];
        if is_collision(&node.name) {
            continue;
        }
        match node.mesh {
            Some(_) => {
                let (base, threshold) = detail_name(&node.name);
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
            None => groups.push(DetailGroup {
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
                }
                .into());
            }
        }
        group.levels.sort_by_key(|level| std::cmp::Reverse(level.0));
        group.owner = group.levels[0].1;
        for &(_, folded) in &group.levels[1..] {
            let node = &raw[folded];
            if !same_transform(node.transform, raw[group.owner].transform) {
                return Err(Rejection::DetailTransformMismatch {
                    object: node.name.clone(),
                    mesh: key.clone(),
                }
                .into());
            }
            if !node.children.is_empty() {
                return Err(Rejection::DetailHasChildren {
                    object: node.name.clone(),
                }
                .into());
            }
        }
    }
    Ok(groups)
}
