use assets::Threshold;
use gltf::Node;

use crate::{AssetImportError, Rejection};

use super::{
    CollisionContent, DetailContent, Materials, MeshContent, ModelContent, NodeContent, RawNode,
    collision::{
        CollisionSource, collision_hull, is_collision, pending_collisions,
        validate_collision_objects,
    },
    content_index,
    detail::detail_name,
    primitives::read_primitives,
    transform::{Matrix, composition, multiply, node_transform, same_matrix, same_transform},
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
    let mut world = vec![[[0.0; 4]; 4]; raw.len()];
    world_transforms(&raw, 0, None, &mut world);
    let collisions = pending_collisions(&raw)?;
    let mut builder = ModelBuilder {
        buffers,
        materials,
        nodes: Vec::new(),
        node_meshes: Vec::new(),
        meshes: Vec::new(),
        chains: Vec::new(),
        owners: Vec::new(),
    };
    let root_node = builder.emit(&raw, &root_group(&raw))?;
    builder.attach_collisions(&raw, &world, collisions)?;
    let name = match builder.nodes[0].name.is_empty() {
        true => format!("{stem}_{root_index}"),
        false => builder.nodes[0].name.clone(),
    };
    Ok(ModelContent {
        name,
        roots: vec![root_node],
        nodes: builder.nodes,
        node_meshes: builder.node_meshes,
        meshes: builder.meshes,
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
    meshes: Vec<MeshContent>,
    chains: Vec<(ChainKey, u32)>,
    owners: Vec<(String, usize)>,
}

impl ModelBuilder<'_> {
    fn emit_children(
        &mut self,
        raw: &[RawNode<'_>],
        children: &[usize],
    ) -> Result<Vec<u32>, AssetImportError> {
        let groups = group_children(raw, children)?;
        let mut emitted = Vec::with_capacity(groups.len());
        for &child in children {
            if let Some(group) = groups.iter().find(|group| group.owner == child) {
                emitted.push(self.emit(raw, group)?);
            }
        }
        Ok(emitted)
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
            if !self.owners.iter().any(|(known, _)| known.as_str() == name) {
                self.owners.push((name.to_owned(), group.owner));
            }
        }
        Ok(index)
    }

    fn attach_collisions(
        &mut self,
        raw: &[RawNode<'_>],
        world: &[Matrix],
        sources: Vec<CollisionSource>,
    ) -> Result<(), AssetImportError> {
        for source in sources {
            let object = source
                .hulls
                .first()
                .expect("a collision source has a hull")
                .1;
            let mesh = self
                .meshes
                .iter()
                .position(|mesh| mesh.name == source.base)
                .ok_or_else(|| Rejection::CollisionMeshNotDrawn {
                    object: raw[object].name.clone(),
                    mesh: source.base.clone(),
                })?;
            let owner = self
                .owners
                .iter()
                .find(|(name, _)| *name == source.base)
                .expect("an interned mesh has an owning node")
                .1;
            let mut single = Vec::new();
            let mut numbered = Vec::new();
            for &(form, node) in &source.hulls {
                match form {
                    Some(index) => numbered.push((index, node)),
                    None => single.push(node),
                }
            }
            if !single.is_empty() && !numbered.is_empty() {
                return Err(Rejection::CollisionFormsMixed {
                    mesh: source.base.clone(),
                }
                .into());
            }
            let ordered = match single.is_empty() {
                true => {
                    numbered.sort_by_key(|&(index, _)| index);
                    if let Some(pair) = numbered.windows(2).find(|pair| pair[0].0 == pair[1].0) {
                        return Err(Rejection::CollisionHullIndexRepeated {
                            mesh: source.base.clone(),
                            index: pair[0].0,
                        }
                        .into());
                    }
                    numbered.into_iter().map(|(_, node)| node).collect()
                }
                false => {
                    if single.len() > 1 {
                        return Err(Rejection::CollisionSingleRepeated {
                            mesh: source.base.clone(),
                            count: single.len(),
                        }
                        .into());
                    }
                    single
                }
            };
            let mut hulls = Vec::with_capacity(ordered.len());
            for node in ordered {
                let collision = &raw[node];
                if !same_matrix(&world[node], &world[owner]) {
                    return Err(Rejection::CollisionTransformMismatch {
                        object: collision.name.clone(),
                        mesh: source.base.clone(),
                    }
                    .into());
                }
                let hull_mesh =
                    collision
                        .mesh
                        .as_ref()
                        .ok_or_else(|| Rejection::CollisionWithoutMesh {
                            object: collision.name.clone(),
                        })?;
                hulls.push(collision_hull(hull_mesh, self.buffers, &collision.name)?);
            }
            self.meshes[mesh].collision = Some(CollisionContent { hulls });
        }
        Ok(())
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
            collision: None,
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

fn world_transforms(
    raw: &[RawNode<'_>],
    node: usize,
    parent: Option<&Matrix>,
    world: &mut [Matrix],
) {
    let transform = raw[node].transform;
    let local = composition(transform.translate, transform.rotate, transform.scale);
    let value = match parent {
        Some(parent) => multiply(parent, &local),
        None => local,
    };
    world[node] = value;
    for &child in &raw[node].children {
        world_transforms(raw, child, Some(&value), world);
    }
}
