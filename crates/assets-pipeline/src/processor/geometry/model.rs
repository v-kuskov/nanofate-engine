//! Decides the model that the payload holds from the content alone.

use assets::{NodeAssetTransform, Threshold};

use super::mesh;
use crate::{
    Rejection,
    content::{Content, Geometry, GeometryIndex, Node, NodeIndex},
};

/// The model that one content root and its content children become.
pub(super) struct ModelPlan {
    pub(super) name: String,
    pub(super) roots: Vec<u32>,
    pub(super) nodes: Vec<NodePlan>,
    pub(super) meshes: Vec<MeshPlan>,
    pub(super) colliders: Vec<GeometryIndex>,
}

/// One node of a model plan, before the payload holds it.
pub(super) struct NodePlan {
    pub(super) name: String,
    pub(super) transform: NodeAssetTransform,
    pub(super) children: Vec<u32>,
    pub(super) mesh: Option<u32>,
    pub(super) collider: Option<u32>,
}

/// One mesh of a model plan, with its detail levels.
pub(super) struct MeshPlan {
    pub(super) name: String,
    pub(super) levels: Vec<(Threshold, NodeIndex)>,
}

/// The content children that one node emits as payload nodes.
enum Group {
    Single(NodeIndex),
    Detail {
        base: String,
        levels: Vec<(Threshold, NodeIndex)>,
    },
}

impl Group {
    fn owner(&self) -> NodeIndex {
        match self {
            Self::Single(node) => *node,
            Self::Detail { levels, .. } => levels[0].1,
        }
    }

    fn base(&self) -> Option<&str> {
        match self {
            Self::Single(_) => None,
            Self::Detail { base, .. } => Some(base),
        }
    }

    fn push_level(&mut self, level: (Threshold, NodeIndex)) -> bool {
        match self {
            Self::Single(_) => false,
            Self::Detail { levels, .. } => {
                levels.push(level);
                true
            }
        }
    }

    fn levels(&self, content: &Content) -> Vec<(Threshold, NodeIndex)> {
        match self {
            Self::Single(node) => vec![(split(&content.node(*node).name).1, *node)],
            Self::Detail { levels, .. } => levels.clone(),
        }
    }
}

/// Returns the model that `root` and its content children become.
pub(super) fn plan(content: &Content, root: NodeIndex) -> Result<ModelPlan, Rejection> {
    validate_root(content, root)?;
    let mut builder = Builder {
        content,
        nodes: Vec::new(),
        meshes: Vec::new(),
        chains: Vec::new(),
        colliders: Vec::new(),
    };
    let root_node = builder.plan_node(root, &Group::Single(root))?;
    Ok(ModelPlan {
        name: builder.nodes[root_node as usize].name.clone(),
        roots: vec![root_node],
        nodes: builder.nodes,
        meshes: builder.meshes,
        colliders: builder.colliders,
    })
}

pub(super) fn level_geometry(content: &Content, node: NodeIndex) -> &Geometry {
    content.geometry(level_geometry_index(content, node))
}

fn level_geometry_index(content: &Content, node: NodeIndex) -> GeometryIndex {
    content
        .node(node)
        .geometry
        .expect("a detail level names a node with a geometry")
}

struct Builder<'a> {
    content: &'a Content,
    nodes: Vec<NodePlan>,
    meshes: Vec<MeshPlan>,
    chains: Vec<(Vec<(Threshold, GeometryIndex)>, u32)>,
    colliders: Vec<GeometryIndex>,
}

impl Builder<'_> {
    fn plan_node(&mut self, node: NodeIndex, group: &Group) -> Result<u32, Rejection> {
        let content = self.content;
        let entry = content.node(node);
        let index = index_of(self.nodes.len())?;
        let collision = is_collision(&entry.name);
        let collider_geometry = collision
            .then(|| collision_geometry(content, node))
            .transpose()?;
        let name = stored_name(entry, collision);
        self.nodes.push(NodePlan {
            name: name.clone(),
            transform: NodeAssetTransform {
                translate: entry.translate,
                rotate: entry.rotate,
                scale: entry.scale,
            },
            children: Vec::new(),
            mesh: None,
            collider: None,
        });
        let groups = groups_of(content, &entry.children)?;
        let mut children = Vec::with_capacity(entry.children.len());
        for &child in &entry.children {
            if let Some(child_group) = groups.iter().find(|candidate| candidate.owner() == child) {
                children.push(self.plan_node(child, child_group)?);
            }
        }
        let mesh = match collider_geometry {
            Some(_) => None,
            None if entry.geometry.is_some() => {
                Some(self.intern_mesh(&name, &group.levels(content))?)
            }
            None => None,
        };
        let collider = collider_geometry
            .map(|geometry| self.intern_collider(geometry))
            .transpose()?;
        let plan = &mut self.nodes[index as usize];
        plan.children = children;
        plan.mesh = mesh;
        plan.collider = collider;
        Ok(index)
    }

    fn intern_mesh(
        &mut self,
        name: &str,
        levels: &[(Threshold, NodeIndex)],
    ) -> Result<u32, Rejection> {
        let key = levels
            .iter()
            .map(|&(threshold, node)| (threshold, level_geometry_index(self.content, node)))
            .collect::<Vec<_>>();
        if let Some((_, mesh)) = self.chains.iter().find(|(candidate, _)| *candidate == key) {
            return Ok(*mesh);
        }
        let index = index_of(self.meshes.len())?;
        self.meshes.push(MeshPlan {
            name: name.to_owned(),
            levels: levels.to_vec(),
        });
        self.chains.push((key, index));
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
}

fn stored_name(node: &Node, collision: bool) -> String {
    match node.geometry {
        Some(_) if !collision => split(&node.name).0.to_owned(),
        _ => node.name.clone(),
    }
}

fn groups_of(content: &Content, children: &[NodeIndex]) -> Result<Vec<Group>, Rejection> {
    let mut groups: Vec<Group> = Vec::new();
    for &child in children {
        let node = content.node(child);
        if node.geometry.is_none() || is_collision(&node.name) {
            groups.push(Group::Single(child));
            continue;
        }
        let (base, threshold) = split(&node.name);
        let joined = groups
            .iter_mut()
            .find(|group| group.base() == Some(base))
            .is_some_and(|group| group.push_level((threshold, child)));
        if !joined {
            groups.push(Group::Detail {
                base: base.to_owned(),
                levels: vec![(threshold, child)],
            });
        }
    }
    let mut folded = Vec::with_capacity(groups.len());
    for mut group in groups {
        fold(content, &mut group)?;
        folded.push(collapse(group));
    }
    Ok(folded)
}

fn fold(content: &Content, group: &mut Group) -> Result<(), Rejection> {
    let Group::Detail { base, levels } = group else {
        return Ok(());
    };
    if levels.len() < 2 {
        return Ok(());
    }
    for (position, &(threshold, _)) in levels.iter().enumerate() {
        if levels[position + 1..]
            .iter()
            .any(|&(other, _)| other == threshold)
        {
            return Err(Rejection::DuplicateDetailThreshold {
                mesh: base.clone(),
                threshold: threshold.get(),
            });
        }
    }
    levels.sort_by_key(|&(threshold, _)| std::cmp::Reverse(threshold));
    let owner = content.node(levels[0].1);
    for &(_, folded) in &levels[1..] {
        let node = content.node(folded);
        if !same_transform(node, owner) {
            return Err(Rejection::DetailTransformMismatch {
                object: node.name.clone(),
                mesh: base.clone(),
            });
        }
        if !node.children.is_empty() {
            return Err(Rejection::DetailHasChildren {
                object: node.name.clone(),
            });
        }
    }
    Ok(())
}

fn collapse(group: Group) -> Group {
    match group {
        Group::Detail { levels, .. } if levels.len() == 1 => Group::Single(levels[0].1),
        other => other,
    }
}

fn same_transform(node: &Node, owner: &Node) -> bool {
    node.translate == owner.translate && node.rotate == owner.rotate && node.scale == owner.scale
}

const COLLISION_PREFIX: &str = "COL-";

fn is_collision(name: &str) -> bool {
    name.starts_with(COLLISION_PREFIX)
}

fn validate_root(content: &Content, root: NodeIndex) -> Result<(), Rejection> {
    let node = content.node(root);
    if is_collision(&node.name) {
        return Err(Rejection::CollisionIsRoot {
            object: node.name.clone(),
        });
    }
    Ok(())
}

fn collision_geometry(content: &Content, node: NodeIndex) -> Result<GeometryIndex, Rejection> {
    let entry = content.node(node);
    if !entry.children.is_empty() {
        return Err(Rejection::CollisionHasChildren {
            object: entry.name.clone(),
        });
    }
    let Some(geometry) = entry.geometry else {
        return Err(Rejection::CollisionWithoutMesh {
            object: entry.name.clone(),
        });
    };
    if !content
        .geometry(geometry)
        .primitives
        .iter()
        .any(|primitive| mesh::Source::new(primitive).has_surface())
    {
        return Err(Rejection::CollisionWithoutTriangles {
            object: entry.name.clone(),
        });
    }
    Ok(geometry)
}

fn split(name: &str) -> (&str, Threshold) {
    suffix(name).unwrap_or((name, Threshold::ZERO))
}

fn suffix(name: &str) -> Option<(&str, Threshold)> {
    let (base, digits) = name.rsplit_once('-')?;
    if base.is_empty() || digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let threshold = u8::try_from(digits.parse::<u32>().ok()?).ok()?;
    (threshold <= 100).then_some((base, Threshold::from(threshold)))
}

fn index_of(value: usize) -> Result<u32, Rejection> {
    u32::try_from(value).map_err(|_| Rejection::IndexOverflow)
}
