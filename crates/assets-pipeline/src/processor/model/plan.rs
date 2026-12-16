// SPDX-License-Identifier: GPL-3.0-or-later

use assets::{NodeAssetTransform, Threshold};
use glam::{Mat3, Quat, Vec3};

use super::{mesh, stream_index};
use crate::{
    AssetProcessingError,
    content::{Geometry, GeometryContent, GeometryIndex, Node, NodeIndex},
};

pub(super) struct ModelPlan {
    pub(super) nodes: Vec<NodePlan>,
    pub(super) meshes: Vec<MeshPlan>,
    pub(super) colliders: Vec<GeometryIndex>,
}

pub(super) struct NodePlan {
    pub(super) name: String,
    pub(super) transform: NodeAssetTransform,
    pub(super) children: Vec<u32>,
    pub(super) mesh: Option<u32>,
    pub(super) collider: Option<u32>,
}

pub(super) struct MeshPlan {
    pub(super) name: String,
    pub(super) levels: Vec<(Threshold, NodeIndex)>,
}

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

    fn levels_mut(&mut self, base: &str) -> Option<&mut Vec<(Threshold, NodeIndex)>> {
        match self {
            Self::Detail {
                base: candidate,
                levels,
            } if candidate == base => Some(levels),
            _ => None,
        }
    }

    fn levels(&self, content: &GeometryContent) -> Vec<(Threshold, NodeIndex)> {
        match self {
            Self::Single(node) => vec![(split(&content.node(*node).name).1, *node)],
            Self::Detail { levels, .. } => levels.clone(),
        }
    }
}

/// The rotation and scale that the Node a Model is cooked from carries in the
/// world space of the content.
///
/// Node 0 of the Model carries an identity transform, so this rotation and scale
/// move onto the children of that Node and its translation is dropped.
struct Normalization {
    rotation: Quat,
    scale: Vec3,
}

impl Normalization {
    /// Returns the rotation and scale of `node`.
    ///
    /// The root of the content carries an identity transform, and a Model is
    /// cooked from that root or from one of its children, so the world transform
    /// of `node` is its own.
    fn of(node: &Node) -> Self {
        Self {
            rotation: Quat::from_array(node.rotate).normalize(),
            scale: Vec3::from_array(node.scale),
        }
    }

    /// Returns `transform` with this rotation and scale applied and no
    /// translation added.
    fn apply(&self, transform: NodeAssetTransform) -> NodeAssetTransform {
        let linear = Mat3::from_quat(self.rotation) * Mat3::from_diagonal(self.scale);
        NodeAssetTransform {
            translate: (linear * Vec3::from_array(transform.translate)).to_array(),
            rotate: (self.rotation * Quat::from_array(transform.rotate)).to_array(),
            scale: (self.scale * Vec3::from_array(transform.scale)).to_array(),
        }
    }

    /// Returns `true` when this rotation and scale cannot move onto
    /// `transform` without shear.
    ///
    /// A translate, quaternion, and scale transform expresses every composition
    /// in which a scale that is not the same on all three axes meets no rotation
    /// below it. A rotation below such a scale shears, and no quaternion and
    /// scale states the result.
    #[expect(
        clippy::float_cmp,
        reason = "the check asks whether the two scales are the same value, not whether they are near each other"
    )]
    fn loses(&self, transform: NodeAssetTransform) -> bool {
        let uniform = self.scale.x == self.scale.y && self.scale.y == self.scale.z;
        !uniform && Quat::from_array(transform.rotate) != Quat::IDENTITY
    }
}

pub(super) fn plan(
    content: &GeometryContent,
    root: NodeIndex,
) -> Result<ModelPlan, AssetProcessingError> {
    let entry = content.node(root);
    if is_collision(&entry.name) {
        log::warn!(
            "collision object {} is a model root and keeps no collider",
            entry.name
        );
    }
    let normalization = Normalization::of(entry);
    let mut builder = Builder {
        content,
        nodes: Vec::new(),
        meshes: Vec::new(),
        chains: Vec::new(),
        colliders: Vec::new(),
    };
    let root_node = builder.plan_node(root, &Group::Single(root), false)?;
    builder.nodes[root_node as usize].transform = NodeAssetTransform::IDENTITY;
    let children = builder.nodes[root_node as usize].children.clone();
    for child in children {
        let plan = &mut builder.nodes[child as usize];
        if normalization.loses(plan.transform) {
            log::warn!(
                "the child {} of {} carries a rotation below a non-uniform scale, which a translate, quaternion, and scale transform cannot express, so its transform cooks lossily",
                plan.name,
                entry.name
            );
        }
        plan.transform = normalization.apply(plan.transform);
    }
    Ok(ModelPlan {
        nodes: builder.nodes,
        meshes: builder.meshes,
        colliders: builder.colliders,
    })
}

pub(super) fn name(content: &GeometryContent, root: NodeIndex) -> String {
    let entry = content.node(root);
    stored_name(entry, is_collision(&entry.name))
}

pub(super) fn level_geometry(content: &GeometryContent, node: NodeIndex) -> &Geometry {
    content.geometry(level_geometry_index(content, node))
}

fn level_geometry_index(content: &GeometryContent, node: NodeIndex) -> GeometryIndex {
    content
        .node(node)
        .geometry
        .expect("a detail level names a node with a geometry")
}

struct Builder<'a> {
    content: &'a GeometryContent,
    nodes: Vec<NodePlan>,
    meshes: Vec<MeshPlan>,
    chains: Vec<(Vec<(Threshold, GeometryIndex)>, u32)>,
    colliders: Vec<GeometryIndex>,
}

impl Builder<'_> {
    fn plan_node(
        &mut self,
        node: NodeIndex,
        group: &Group,
        collision: bool,
    ) -> Result<u32, AssetProcessingError> {
        let content = self.content;
        let entry = content.node(node);
        let index = stream_index(self.nodes.len())?;
        let collider_geometry = if collision {
            collision_geometry(content, node)
        } else {
            None
        };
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
        let groups = groups_of(content, &entry.children);
        let mut children = Vec::with_capacity(entry.children.len());
        for &child in &entry.children {
            if let Some(child_group) = groups.iter().find(|candidate| candidate.owner() == child) {
                let collision = is_collision(&content.node(child).name);
                children.push(self.plan_node(child, child_group, collision)?);
            }
        }
        let mesh = if collision || entry.geometry.is_none() {
            None
        } else {
            Some(self.intern_mesh(&name, &group.levels(content))?)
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
    ) -> Result<u32, AssetProcessingError> {
        let key = levels
            .iter()
            .map(|&(threshold, node)| (threshold, level_geometry_index(self.content, node)))
            .collect::<Vec<_>>();
        if let Some((_, mesh)) = self.chains.iter().find(|(candidate, _)| *candidate == key) {
            return Ok(*mesh);
        }
        let index = stream_index(self.meshes.len())?;
        self.meshes.push(MeshPlan {
            name: name.to_owned(),
            levels: levels.to_vec(),
        });
        self.chains.push((key, index));
        Ok(index)
    }

    fn intern_collider(&mut self, geometry: GeometryIndex) -> Result<u32, AssetProcessingError> {
        if let Some(position) = self
            .colliders
            .iter()
            .position(|candidate| *candidate == geometry)
        {
            return stream_index(position);
        }
        let index = stream_index(self.colliders.len())?;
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

fn groups_of(content: &GeometryContent, children: &[NodeIndex]) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for &child in children {
        let node = content.node(child);
        if node.geometry.is_none() || is_collision(&node.name) {
            groups.push(Group::Single(child));
            continue;
        }
        let (base, threshold) = split(&node.name);
        match groups.iter_mut().find_map(|group| group.levels_mut(base)) {
            Some(levels) => levels.push((threshold, child)),
            None => groups.push(Group::Detail {
                base: base.to_owned(),
                levels: vec![(threshold, child)],
            }),
        }
    }
    let mut folded = Vec::with_capacity(groups.len());
    for mut group in groups {
        fold(content, &mut group);
        folded.push(collapse(group));
    }
    folded
}

fn fold(content: &GeometryContent, group: &mut Group) {
    let Group::Detail { base, levels } = group else {
        return;
    };
    let mut unique = Vec::with_capacity(levels.len());
    for &(threshold, node) in levels.iter() {
        if unique.iter().any(|&(other, _)| other == threshold) {
            log::warn!(
                "detail object {} of node group {base} repeats threshold {} and is dropped",
                content.node(node).name,
                threshold.get()
            );
            continue;
        }
        unique.push((threshold, node));
    }
    *levels = unique;
    if levels.len() < 2 {
        return;
    }
    levels.sort_by_key(|&(threshold, _)| std::cmp::Reverse(threshold));
    let owner = content.node(levels[0].1);
    let mut kept = Vec::with_capacity(levels.len());
    kept.push(levels[0]);
    for &(threshold, folded) in &levels[1..] {
        let node = content.node(folded);
        if !same_transform(node, owner) {
            log::warn!(
                "detail object {} does not share the transform of node group {base} and is dropped",
                node.name
            );
            continue;
        }
        if !node.children.is_empty() {
            log::warn!(
                "detail object {} of node group {base} has children and is dropped",
                node.name
            );
            continue;
        }
        kept.push((threshold, folded));
    }
    *levels = kept;
}

fn collapse(group: Group) -> Group {
    match group {
        Group::Detail { levels, .. } if levels.len() == 1 => Group::Single(levels[0].1),
        other => other,
    }
}

#[expect(
    clippy::float_cmp,
    reason = "a node copies the transform of its owner, so equality asks whether the copy is exact"
)]
fn same_transform(node: &Node, owner: &Node) -> bool {
    node.translate == owner.translate && node.rotate == owner.rotate && node.scale == owner.scale
}

const COLLISION_PREFIX: &str = "COL-";

fn is_collision(name: &str) -> bool {
    name.starts_with(COLLISION_PREFIX)
}

fn collision_geometry(content: &GeometryContent, node: NodeIndex) -> Option<GeometryIndex> {
    let entry = content.node(node);
    if !entry.children.is_empty() {
        log::warn!(
            "collision object {} has children and is dropped",
            entry.name
        );
        return None;
    }
    let Some(geometry) = entry.geometry else {
        log::warn!("collision object {} has no mesh and is dropped", entry.name);
        return None;
    };
    if !content
        .geometry(geometry)
        .primitives
        .iter()
        .any(mesh::has_surface)
    {
        log::warn!(
            "collision object {} has no triangles and is dropped",
            entry.name
        );
        return None;
    }
    Some(geometry)
}

fn split(name: &str) -> (&str, Threshold) {
    suffix(name).unwrap_or((name, Threshold::ZERO))
}

fn suffix(name: &str) -> Option<(&str, Threshold)> {
    let (base, digits) = name.rsplit_once('-')?;
    if base.is_empty() || digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let value = u8::try_from(digits.parse::<u32>().ok()?).ok()?;
    Some((base, Threshold::new(value)?))
}
