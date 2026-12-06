//! Builds a geometry payload from pushed records.

use glam::Vec3;

use crate::{
    CollisionAssetGroup, CollisionMeshAsset, CollisionVertex, GeometryAsset,
    GpuPackedStaticVertexAttributes, GpuPackedStaticVertexPosition, MaterialAsset, MeshAsset,
    MeshBoundsAsset, MeshDetailAsset, MeshLodAsset, MeshletAsset, MeshletAssetBounds, ModelAsset,
    NodeAsset, NodeAssetTransform, Threshold,
};

/// One material and the name stored at its index.
#[derive(Debug)]
pub struct MaterialRecord {
    /// Name of the material.
    pub name: String,
    /// The material.
    pub material: MaterialAsset,
}

/// One mesh of a model.
#[derive(Debug, Clone, Copy)]
pub struct MeshRecord<'a> {
    /// Mesh name, unique inside the model.
    pub name: &'a str,
    /// Bounds sphere of the mesh, in the owning node's space.
    pub bounds: MeshBoundsAsset,
}

/// One convex hull of a collision group, wound outward, with local 16-bit
/// indices.
#[derive(Debug, Clone, Copy)]
pub struct HullRecord<'a> {
    /// Hull vertices, in the space of the node that carries the group.
    pub vertices: &'a [[f32; 3]],
    /// Triangle list of local vertex indices.
    pub indices: &'a [u16],
}

/// One model: its node forest, the meshes its nodes draw, and the collision
/// groups they carry.
#[derive(Debug, Clone, Copy)]
pub struct ModelRecord<'a> {
    /// Model name, unique in the payload.
    pub name: &'a str,
    /// Roots of the node forest.
    pub roots: &'a [u32],
    /// Every node of the forest.
    pub nodes: &'a [NodeAsset],
    /// Local transform of each node, parallel to `nodes`.
    pub transformations: &'a [NodeAssetTransform],
    /// Name of each node, parallel to `nodes`.
    pub node_names: &'a [String],
    /// The mesh each node draws, as (node, model-local mesh).
    pub node_meshes: &'a [(u32, u32)],
    /// The collision group each node carries, as (node, model-local group).
    pub node_colliders: &'a [(u32, u32)],
}

/// One detail level of a mesh.
#[derive(Debug, Clone, Copy)]
pub struct DetailRecord {
    /// Threshold of the level, in 0..=100 per cent of screen height.
    pub threshold: Threshold,
}

/// One meshlet of a detail level.
#[derive(Debug, Clone, Copy)]
pub struct MeshletRecord<'a> {
    /// Index into the materials the builder holds.
    pub material_index: u32,
    /// Packed bounds of the meshlet, against the bounds sphere of its mesh.
    pub bounds: MeshletAssetBounds,
    /// Vertices of the meshlet's window.
    pub positions: &'a [GpuPackedStaticVertexPosition],
    /// Attributes of the meshlet's window, parallel to `positions`.
    pub attributes: &'a [GpuPackedStaticVertexAttributes],
    /// Triangle strip of local index bytes.
    pub strip: &'a [u8],
}

/// Collects the records of one payload and derives every range.
///
/// A writer records its start index when it opens and its count when it drops,
/// so one range is the work of one writer. [`GeometryAssetBuilder::finish`]
/// checks the laws the layout can still break.
#[derive(Debug)]
pub struct GeometryAssetBuilder {
    asset: GeometryAsset,
}

impl Default for GeometryAssetBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl GeometryAssetBuilder {
    /// Creates an empty builder.
    #[must_use]
    pub fn new() -> Self {
        Self {
            asset: GeometryAsset {
                positions: Vec::new(),
                attributes: Vec::new(),
                collision_vertices: Vec::new(),
                collision_indices: Vec::new(),
                indices: Vec::new(),
                materials: Vec::new(),
                material_names: Vec::new(),
                meshlet_bounds: Vec::new(),
                meshlets: Vec::new(),
                details: Vec::new(),
                meshes: Vec::new(),
                mesh_names: Vec::new(),
                bounds: Vec::new(),
                collision_groups: Vec::new(),
                collision_meshes: Vec::new(),
                models: Vec::new(),
                model_names: Vec::new(),
            },
        }
    }

    /// Adds one material and its name; the index is the push order.
    pub fn push_material(&mut self, material: MaterialRecord) {
        self.asset.material_names.push(material.name);
        self.asset.materials.push(material.material);
    }

    /// Adds one model and returns the writer that fills its meshes and
    /// collision groups.
    pub fn push_model(&mut self, model: ModelRecord<'_>) -> ModelWriter<'_> {
        let first_mesh = index(self.asset.meshes.len());
        let first_group = index(self.asset.collision_groups.len());
        let node_meshes = model
            .node_meshes
            .iter()
            .map(|&(node, mesh)| (node, first_mesh + mesh))
            .collect();
        let node_colliders = model
            .node_colliders
            .iter()
            .map(|&(node, group)| (node, first_group + group))
            .collect();
        self.asset.models.push(ModelAsset {
            roots: model.roots.to_vec(),
            nodes: model.nodes.to_vec(),
            transformations: model.transformations.to_vec(),
            node_names: model.node_names.to_vec(),
            node_meshes,
            node_colliders,
            first_mesh,
            mesh_count: 0,
            first_collision_group: first_group,
            collision_group_count: 0,
        });
        self.asset.model_names.push(model.name.to_owned());
        ModelWriter {
            model: self.asset.models.len() - 1,
            first_mesh,
            first_group,
            builder: self,
        }
    }

    /// Returns the finished payload.
    ///
    /// # Panics
    ///
    /// Panics when a law of the payload is broken: a repeated model name, a
    /// repeated mesh name inside one model, a node that two parents reach or
    /// that no root reaches, thresholds that are not strictly descending, an
    /// empty detail level that is not the last one, or a packed meshlet sphere
    /// that does not enclose every vertex of its window.
    #[must_use]
    pub fn finish(self) -> GeometryAsset {
        let asset = self.asset;
        check_model_names(&asset);
        check_forests(&asset);
        check_mesh_names(&asset);
        check_thresholds(&asset);
        check_colliders(&asset);
        check_spheres(&asset);
        asset
    }
}

/// Writes the meshes and collision groups of one model.
pub struct ModelWriter<'a> {
    builder: &'a mut GeometryAssetBuilder,
    model: usize,
    first_mesh: u32,
    first_group: u32,
}

impl ModelWriter<'_> {
    /// Adds one mesh and returns the writer that fills its detail levels.
    pub fn push_mesh(&mut self, mesh: MeshRecord<'_>) -> MeshWriter<'_> {
        let first_detail = index(self.builder.asset.details.len());
        let name_index = index(self.builder.asset.mesh_names.len());
        self.builder.asset.mesh_names.push(mesh.name.to_owned());
        self.builder.asset.meshes.push(MeshAsset {
            first_detail,
            detail_count: 0,
            name_index,
        });
        self.builder.asset.bounds.push(mesh.bounds);
        MeshWriter {
            mesh: self.builder.asset.meshes.len() - 1,
            first_detail,
            builder: &mut *self.builder,
        }
    }

    /// Adds one collision group and returns the writer that fills its hulls.
    pub fn push_collider(&mut self) -> CollisionWriter<'_> {
        let first_collision_mesh = index(self.builder.asset.collision_meshes.len());
        self.builder
            .asset
            .collision_groups
            .push(CollisionAssetGroup {
                first_collision_mesh,
                collision_mesh_count: 0,
            });
        CollisionWriter {
            group: self.builder.asset.collision_groups.len() - 1,
            first_collision_mesh,
            builder: &mut *self.builder,
        }
    }
}

impl Drop for ModelWriter<'_> {
    fn drop(&mut self) {
        let meshes = index(self.builder.asset.meshes.len()) - self.first_mesh;
        let groups = index(self.builder.asset.collision_groups.len()) - self.first_group;
        self.builder.asset.models[self.model].mesh_count = meshes;
        self.builder.asset.models[self.model].collision_group_count = groups;
    }
}

/// Writes the hulls of one collision group.
pub struct CollisionWriter<'a> {
    builder: &'a mut GeometryAssetBuilder,
    group: usize,
    first_collision_mesh: u32,
}

impl CollisionWriter<'_> {
    /// Adds one hull.
    pub fn push_hull(&mut self, hull: HullRecord<'_>) {
        let asset = &mut self.builder.asset;
        let first_collision_vertex = index(asset.collision_vertices.len());
        let first_collision_index = index(asset.collision_indices.len());
        asset
            .collision_vertices
            .extend(hull.vertices.iter().map(|position| CollisionVertex {
                position: *position,
            }));
        asset.collision_indices.extend_from_slice(hull.indices);
        asset.collision_meshes.push(CollisionMeshAsset {
            first_collision_vertex,
            first_collision_index,
            collision_triangles: index(hull.indices.len() / 3),
        });
    }
}

impl Drop for CollisionWriter<'_> {
    fn drop(&mut self) {
        let count = index(self.builder.asset.collision_meshes.len()) - self.first_collision_mesh;
        self.builder.asset.collision_groups[self.group].collision_mesh_count = count;
    }
}

/// Writes the detail levels of one mesh.
pub struct MeshWriter<'a> {
    builder: &'a mut GeometryAssetBuilder,
    mesh: usize,
    first_detail: u32,
}

impl MeshWriter<'_> {
    /// Adds one detail level and returns the writer that fills its geometry.
    pub fn push_detail(&mut self, detail: DetailRecord) -> DetailWriter<'_> {
        self.builder.asset.details.push(MeshDetailAsset {
            threshold: detail.threshold.get(),
            lod: None,
        });
        DetailWriter {
            detail: self.builder.asset.details.len() - 1,
            builder: &mut *self.builder,
        }
    }
}

impl Drop for MeshWriter<'_> {
    fn drop(&mut self) {
        let count = index(self.builder.asset.details.len()) - self.first_detail;
        self.builder.asset.meshes[self.mesh].detail_count = count;
    }
}

/// Writes the geometry of one detail level.
pub struct DetailWriter<'a> {
    builder: &'a mut GeometryAssetBuilder,
    detail: usize,
}

impl DetailWriter<'_> {
    /// Gives the level geometry with its quantization scales and returns the
    /// writer that fills its meshlets.
    ///
    /// # Panics
    ///
    /// Panics when the level already has geometry.
    pub fn push_lod(&mut self, position_scale: f32, uv_scale: f32) -> LodWriter<'_> {
        assert!(
            self.builder.asset.details[self.detail].lod.is_none(),
            "a detail level holds one lod"
        );
        let first_meshlet = index(self.builder.asset.meshlets.len());
        self.builder.asset.details[self.detail].lod = Some(MeshLodAsset {
            first_meshlet,
            meshlet_count: 0,
            position_scale,
            uv_scale,
        });
        LodWriter {
            detail: self.detail,
            first_meshlet,
            builder: &mut *self.builder,
        }
    }
}

/// Writes the meshlets of one detail level.
pub struct LodWriter<'a> {
    builder: &'a mut GeometryAssetBuilder,
    detail: usize,
    first_meshlet: u32,
}

impl LodWriter<'_> {
    /// Adds one meshlet.
    ///
    /// # Panics
    ///
    /// Panics when the streams of the meshlet disagree in length or when its
    /// window or its strip does not fit the record.
    pub fn push_meshlet(&mut self, meshlet: MeshletRecord<'_>) {
        assert_eq!(
            meshlet.positions.len(),
            meshlet.attributes.len(),
            "the position and attribute streams of a meshlet are not parallel"
        );
        let triangles = meshlet
            .strip
            .len()
            .checked_sub(2)
            .expect("a meshlet strip holds at least one triangle");
        let asset = &mut self.builder.asset;
        let first_vertex = index(asset.positions.len());
        let first_index = index(asset.indices.len());
        asset.positions.extend_from_slice(meshlet.positions);
        asset.attributes.extend_from_slice(meshlet.attributes);
        asset.indices.extend_from_slice(meshlet.strip);
        asset.meshlets.push(MeshletAsset {
            first_vertex,
            first_index,
            triangle_count: u16::try_from(triangles)
                .expect("a meshlet strip holds at most 65535 triangles"),
            vertex_count: u16::try_from(meshlet.positions.len())
                .expect("a meshlet window holds at most 65535 vertices"),
            material_index: meshlet.material_index,
        });
        asset.meshlet_bounds.push(meshlet.bounds);
    }

    /// Returns whether the level has no meshlet.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        index(self.builder.asset.meshlets.len()) == self.first_meshlet
    }
}

impl Drop for LodWriter<'_> {
    fn drop(&mut self) {
        let count = index(self.builder.asset.meshlets.len()) - self.first_meshlet;
        if let Some(lod) = &mut self.builder.asset.details[self.detail].lod {
            lod.meshlet_count = count;
        }
    }
}

fn check_colliders(asset: &GeometryAsset) {
    let mut owners = vec![false; asset.collision_groups.len()];
    for (position, model) in asset.models.iter().enumerate() {
        let first = model.first_collision_group as usize;
        let end = first + model.collision_group_count as usize;
        assert!(
            end <= asset.collision_groups.len(),
            "the collision groups of model {position} range outside the group array"
        );
        let groups = &asset.collision_groups[first..end];
        for group in groups {
            assert!(
                group.collision_mesh_count >= 1,
                "a collision group of model {position} holds no hull"
            );
            let end = group.first_collision_mesh as usize + group.collision_mesh_count as usize;
            assert!(
                end <= asset.collision_meshes.len(),
                "a collision group of model {position} ranges outside the hull array"
            );
        }
        for group in owners[first..end].iter_mut() {
            assert!(!*group, "a collision group is owned by two models");
            *group = true;
        }
        let mut carriers = vec![false; model.nodes.len()];
        for &(node, group) in &model.node_colliders {
            let node = node as usize;
            assert!(
                node < model.nodes.len(),
                "a node of model {position} carries a collision group outside its node array"
            );
            assert!(
                (group as usize) < model.collision_group_count as usize,
                "a node of model {position} carries a collision group outside the model's range"
            );
            assert!(
                !carriers[node],
                "a node of model {position} carries two collision groups"
            );
            carriers[node] = true;
        }
    }
    assert!(
        owners.iter().all(|owner| *owner),
        "a collision group belongs to no model"
    );
}

fn check_model_names(asset: &GeometryAsset) {
    for (position, name) in asset.model_names.iter().enumerate() {
        assert!(
            !asset.model_names[..position].contains(name),
            "the model name {name:?} is not unique"
        );
    }
}

fn check_mesh_names(asset: &GeometryAsset) {
    for (position, model) in asset.models.iter().enumerate() {
        let first = model.first_mesh as usize;
        let meshes = &asset.meshes[first..first + model.mesh_count as usize];
        for (offset, mesh) in meshes.iter().enumerate() {
            let name = &asset.mesh_names[mesh.name_index as usize];
            for other in &meshes[offset + 1..] {
                assert!(
                    name != &asset.mesh_names[other.name_index as usize],
                    "the mesh name {name:?} is not unique in model {position}"
                );
            }
        }
    }
}

fn check_forests(asset: &GeometryAsset) {
    for (position, model) in asset.models.iter().enumerate() {
        let node_count = model.nodes.len();
        let mut visits = vec![0u32; node_count];
        let mut linked = vec![false; node_count];
        let mut pending = model.roots.clone();
        while let Some(node) = pending.pop() {
            let index = node as usize;
            assert!(
                index < node_count,
                "a root or node link of model {position} is outside its node array"
            );
            visits[index] += 1;
            assert_eq!(
                visits[index], 1,
                "a node of model {position} is reached more than once from the roots"
            );
            let mut sibling = model.nodes[index].first_child;
            while sibling != NodeAsset::NONE {
                let link = sibling as usize;
                assert!(
                    link < node_count,
                    "a child link of model {position} is outside its node array"
                );
                assert!(
                    !linked[link],
                    "a node of model {position} has two parents or a link cycle"
                );
                linked[link] = true;
                pending.push(sibling);
                sibling = model.nodes[link].next_sibling;
            }
        }
        assert!(
            visits.iter().all(|count| *count == 1),
            "a node of model {position} is not reached from the roots"
        );
    }
}

fn check_thresholds(asset: &GeometryAsset) {
    for (position, mesh) in asset.meshes.iter().enumerate() {
        let first = mesh.first_detail as usize;
        let details = &asset.details[first..first + mesh.detail_count as usize];
        for pair in details.windows(2) {
            assert!(
                pair[0].threshold > pair[1].threshold,
                "the detail thresholds of mesh {position} are not strictly descending"
            );
        }
        let Some((_, before)) = details.split_last() else {
            continue;
        };
        for detail in before {
            assert!(
                detail.lod.is_some(),
                "a detail level of mesh {position} has no geometry and is not the last level"
            );
        }
    }
}

fn check_spheres(asset: &GeometryAsset) {
    for (position, mesh) in asset.meshes.iter().enumerate() {
        let mesh_bounds = asset.bounds[position];
        let unit = mesh_bounds.unit();
        let first_detail = mesh.first_detail as usize;
        for detail in &asset.details[first_detail..first_detail + mesh.detail_count as usize] {
            let Some(lod) = detail.lod else {
                continue;
            };
            let step = lod.position_scale / 32767.0;
            let tolerance = step + 2.0 * unit;
            let first_meshlet = lod.first_meshlet as usize;
            for index in first_meshlet..first_meshlet + lod.meshlet_count as usize {
                let bounds = asset.meshlet_bounds[index].decode(mesh_bounds);
                let center = Vec3::from_array(bounds.center);
                let meshlet = asset.meshlets[index];
                let first_vertex = meshlet.first_vertex as usize;
                let window = &asset.positions
                    [first_vertex..first_vertex + usize::from(meshlet.vertex_count)];
                for vertex in window {
                    let point = Vec3::from_array(vertex.position.map(f32::from))
                        * lod.position_scale
                        / 32767.0;
                    assert!(
                        point.distance(center) <= bounds.radius + tolerance,
                        "{point:?} is outside the bounds sphere of meshlet {index} of mesh {position}"
                    );
                }
            }
        }
    }
}

fn index(value: usize) -> u32 {
    u32::try_from(value).expect("a geometry stream fits in u32")
}
