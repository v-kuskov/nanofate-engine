use assets::{GeometryAsset, NodeAssetTransform, Threshold};

use super::{GeometryImportSettings, collision, detail, payload};
use crate::{
    Rejection,
    content::{Content, Geometry, GeometryIndex, MaterialIndex, Node, NodeIndex},
};

/// Returns the name the model of `root` carries.
pub(super) fn model_name(content: &Content, root: NodeIndex) -> &str {
    let node = content.node(root);
    match node.geometry {
        Some(_) if !collision::is_collision(&node.name) => detail::split(&node.name).0,
        _ => node.name.as_str(),
    }
}

pub(super) fn push(
    asset: &mut GeometryAsset,
    content: &Content,
    root: NodeIndex,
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
    payload::push_model(asset, content, &model, default_material, settings)
}

pub(super) struct Model {
    pub(super) name: String,
    pub(super) roots: Vec<u32>,
    pub(super) nodes: Vec<EmittedNode>,
    pub(super) node_meshes: Vec<(u32, u32)>,
    pub(super) node_colliders: Vec<(u32, u32)>,
    pub(super) meshes: Vec<Mesh>,
    pub(super) colliders: Vec<GeometryIndex>,
}

pub(super) struct EmittedNode {
    pub(super) name: String,
    pub(super) transform: NodeAssetTransform,
    pub(super) children: Vec<u32>,
}

pub(super) struct Mesh {
    pub(super) name: String,
    pub(super) levels: Vec<(Threshold, NodeIndex)>,
}

#[derive(PartialEq, Eq)]
struct LevelKey {
    threshold: Threshold,
    geometry: GeometryIndex,
    materials: Vec<Option<MaterialIndex>>,
}

#[derive(PartialEq, Eq)]
struct ChainKey(Vec<LevelKey>);

struct DetailGroup {
    key: Option<String>,
    owner: NodeIndex,
    levels: Vec<(Threshold, NodeIndex)>,
}

struct Walk<'a> {
    content: &'a Content,
    nodes: Vec<EmittedNode>,
    node_meshes: Vec<(u32, u32)>,
    node_colliders: Vec<(u32, u32)>,
    meshes: Vec<Mesh>,
    colliders: Vec<GeometryIndex>,
    chains: Vec<(ChainKey, u32)>,
}

impl Walk<'_> {
    fn emit(&mut self, node: NodeIndex, group: &DetailGroup) -> Result<u32, Rejection> {
        let content = self.content;
        let entry = content.node(node);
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

    fn intern_collider(&mut self, geometry: GeometryIndex) -> Result<u32, Rejection> {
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

    fn intern_mesh(
        &mut self,
        name: &str,
        levels: &[(Threshold, NodeIndex)],
    ) -> Result<u32, Rejection> {
        let key = ChainKey(
            levels
                .iter()
                .map(|&(threshold, node)| level_key(self.content, threshold, node))
                .collect(),
        );
        if let Some((_, mesh)) = self.chains.iter().find(|(candidate, _)| *candidate == key) {
            return Ok(*mesh);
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

fn level_key(content: &Content, threshold: Threshold, node: NodeIndex) -> LevelKey {
    let geometry = level_geometry(content, node);
    LevelKey {
        threshold,
        geometry: content
            .node(node)
            .geometry
            .expect("a detail level names a node with a geometry"),
        materials: geometry
            .primitives
            .iter()
            .map(|primitive| primitive.material)
            .collect(),
    }
}

pub(super) fn level_geometry(content: &Content, node: NodeIndex) -> &Geometry {
    let geometry = content
        .node(node)
        .geometry
        .expect("a detail level names a node with a geometry");
    content.geometry(geometry)
}

fn root_group(content: &Content, root: NodeIndex) -> DetailGroup {
    let node = content.node(root);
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

fn group_children(
    content: &Content,
    children: &[NodeIndex],
) -> Result<Vec<DetailGroup>, Rejection> {
    let mut groups: Vec<DetailGroup> = Vec::new();
    for &child in children {
        let node = content.node(child);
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
            let node = content.node(folded);
            if !same_transform(node, content.node(group.owner)) {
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

fn index_of(value: usize) -> Result<u32, Rejection> {
    u32::try_from(value).map_err(|_| Rejection::IndexOverflow)
}
