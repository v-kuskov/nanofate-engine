use assets::{
    AssetRef, CollisionAssetGroup, CollisionMeshAsset, CollisionVertex,
    GpuPackedStaticVertexAttributes, GpuPackedStaticVertexPosition, ImageAsset, ImageAssetPurpose,
    MaterialAsset, MeshAsset, MeshBoundsAsset, MeshDetailAsset, MeshLodAsset, MeshletAsset,
    MeshletAssetBounds, ModelAsset, NodeAsset, blob_hash,
};

use super::{
    LevelOutcome, hull, mesh,
    plan::{self, MeshPlan, ModelPlan},
    stream_index,
};
use crate::{
    AssetProcessingError,
    content::{
        GeometryContent, GeometryIndex, ImageContent, ImageData, ImageIndex, Material, Primitive,
        names::{default_material_name, file_stem},
    },
    dependency::{DependencyContext, Held, Request},
    processor::ImageSettings,
};

pub(super) fn empty() -> ModelAsset {
    ModelAsset {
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
        bounds: Vec::new(),
        collision_groups: Vec::new(),
        collision_meshes: Vec::new(),
        nodes: Vec::new(),
        transformations: Vec::new(),
        node_names: Vec::new(),
        node_meshes: Vec::new(),
        node_colliders: Vec::new(),
    }
}

pub(super) fn push_materials(
    asset: &mut ModelAsset,
    content: &GeometryContent,
    dependencies: &mut DependencyContext,
) -> Result<Option<u32>, AssetProcessingError> {
    for material in content.materials() {
        push_material(asset, content, material, dependencies)?;
    }
    if !needs_default_material(content) {
        return Ok(None);
    }
    let index = stream_index(asset.materials.len())?;
    asset
        .material_names
        .push(default_material_name(file_stem(content.source())));
    asset.materials.push(default_material());
    Ok(Some(index))
}

fn push_material(
    asset: &mut ModelAsset,
    content: &GeometryContent,
    material: &Material,
    dependencies: &mut DependencyContext,
) -> Result<(), AssetProcessingError> {
    let base_color_map = image(
        content,
        material.base_color_map,
        ImageAssetPurpose::Texture,
        dependencies,
    )?;
    let metallic_roughness_map = image(
        content,
        material.metallic_roughness_map,
        ImageAssetPurpose::NonColor,
        dependencies,
    )?;
    let normal_map = image(
        content,
        material.normal_map,
        ImageAssetPurpose::Normal,
        dependencies,
    )?;
    let occlusion_map = image(
        content,
        material.occlusion_map,
        ImageAssetPurpose::NonColor,
        dependencies,
    )?;
    let emissive_map = image(
        content,
        material.emissive_map,
        ImageAssetPurpose::Texture,
        dependencies,
    )?;
    asset.material_names.push(material.name.clone());
    asset.materials.push(MaterialAsset {
        base_color: material.base_color,
        metallic: material.metallic,
        roughness: material.roughness,
        emissive_color: material.emissive_color,
        emissive_power: material.emissive_power,
        base_color_map,
        metallic_roughness_map,
        normal_map,
        occlusion_map,
        emissive_map,
    });
    Ok(())
}

fn needs_default_material(content: &GeometryContent) -> bool {
    content
        .geometries()
        .iter()
        .flat_map(|geometry| &geometry.primitives)
        .any(|primitive| primitive.material.is_none())
}

/// Returns the Asset Ref of the image that `index` names, or `None` when the
/// slot holds no image.
///
/// This is the only place that requests an image, which is why an image that no
/// material slot names leaves no trace in the payload. The request names the
/// image processor with the Image Settings of the asking file, which the context
/// hands over, so the slot decides the purpose and the file that asks decides
/// the rest.
fn image(
    content: &GeometryContent,
    index: Option<ImageIndex>,
    purpose: ImageAssetPurpose,
    dependencies: &mut DependencyContext,
) -> Result<Option<AssetRef<ImageAsset>>, AssetProcessingError> {
    let Some(index) = index else {
        return Ok(None);
    };
    let image = content.image(index);
    let settings = ImageSettings {
        purpose,
        ..dependencies.image_settings()?
    };
    let reference = match &image.data {
        ImageData::File(path) => dependencies.import(Request::Source { path, settings })?,
        ImageData::Embedded(bytes) => {
            let content = ImageContent::decode(bytes).ok_or_else(|| {
                log::error!("the image {} does not decode", image.name);
                AssetProcessingError::Unreadable
            })?;
            dependencies.import(Request::Content(Held::image(
                blob_hash(bytes),
                &image.name,
                content,
                settings,
            )))?
        }
    };
    Ok(Some(reference))
}

fn default_material() -> MaterialAsset {
    MaterialAsset {
        base_color: [1.0; 4],
        metallic: 1.0,
        roughness: 1.0,
        emissive_color: [0.0; 3],
        emissive_power: 1.0,
        base_color_map: None,
        metallic_roughness_map: None,
        normal_map: None,
        occlusion_map: None,
        emissive_map: None,
    }
}

pub(super) fn push(
    asset: &mut ModelAsset,
    content: &GeometryContent,
    model: &ModelPlan,
    default_material: Option<u32>,
    cone_weight: f32,
) -> Result<(), AssetProcessingError> {
    let first_mesh = stream_index(asset.meshes.len())?;
    for mesh in &model.meshes {
        push_mesh(asset, content, mesh, default_material, cone_weight)?;
    }
    let first_collision_group = stream_index(asset.collision_groups.len())?;
    for geometry in &model.colliders {
        push_collider(asset, content, *geometry)?;
    }
    let mut nodes = vec![
        NodeAsset {
            next_sibling: NodeAsset::NONE,
            first_child: NodeAsset::NONE,
        };
        model.nodes.len()
    ];
    let mut transformations = Vec::with_capacity(model.nodes.len());
    let mut node_names = Vec::with_capacity(model.nodes.len());
    let mut node_meshes = Vec::new();
    let mut node_colliders = Vec::new();
    for (position, plan) in model.nodes.iter().enumerate() {
        let node = stream_index(position)?;
        if let Some(&first) = plan.children.first() {
            nodes[position].first_child = first;
        }
        for pair in plan.children.windows(2) {
            nodes[pair[0] as usize].next_sibling = pair[1];
        }
        transformations.push(plan.transform);
        node_names.push(plan.name.clone());
        if let Some(mesh) = plan.mesh {
            node_meshes.push((node, first_mesh + mesh));
        }
        if let Some(collider) = plan.collider {
            node_colliders.push((node, first_collision_group + collider));
        }
    }
    asset.nodes = nodes;
    asset.transformations = transformations;
    asset.node_names = node_names;
    asset.node_meshes = node_meshes;
    asset.node_colliders = node_colliders;
    Ok(())
}

pub(super) fn push_mesh(
    asset: &mut ModelAsset,
    content: &GeometryContent,
    mesh: &MeshPlan,
    default_material: Option<u32>,
    cone_weight: f32,
) -> Result<(), AssetProcessingError> {
    let mut levels = Vec::with_capacity(mesh.levels.len());
    for (position, &(threshold, node)) in mesh.levels.iter().enumerate() {
        let primitives = &plan::level_geometry(content, node).primitives;
        let surfaces = primitives
            .iter()
            .map(mesh::Surface::new)
            .collect::<Result<Vec<_>, _>>()?;
        let surfaces = if !primitives.iter().any(mesh::has_surface) {
            if position + 1 != mesh.levels.len() {
                log::warn!(
                    "detail level {} of node group {} has no geometry and is dropped",
                    threshold.get(),
                    mesh.name
                );
                continue;
            }
            None
        } else if !mesh::finite(&surfaces) {
            log::warn!(
                "detail level {} of node group {} has a non-finite vertex and is dropped",
                threshold.get(),
                mesh.name
            );
            continue;
        } else {
            Some(surfaces)
        };
        levels.push((threshold, primitives, surfaces));
    }
    let level_surfaces = levels
        .iter()
        .filter_map(|(_, _, surfaces)| surfaces.as_deref())
        .collect::<Vec<_>>();
    let bounds = mesh::bounds(&level_surfaces);
    asset.bounds.push(bounds);
    let first_detail = stream_index(asset.details.len())?;
    for (threshold, primitives, surfaces) in &levels {
        let Some(surfaces) = surfaces.as_deref() else {
            asset.details.push(MeshDetailAsset {
                threshold: *threshold,
                lod: None,
            });
            continue;
        };
        let first_position = asset.positions.len();
        let first_attribute = asset.attributes.len();
        let first_index = asset.indices.len();
        let first_bound = asset.meshlet_bounds.len();
        let first_meshlet = asset.meshlets.len();
        let first_level = asset.details.len();
        let scales = mesh::scales(surfaces);
        let outcome = push_level(
            asset,
            primitives,
            surfaces,
            bounds,
            default_material,
            cone_weight,
            scales,
        )?;
        if matches!(outcome, LevelOutcome::Skipped) {
            asset.positions.truncate(first_position);
            asset.attributes.truncate(first_attribute);
            asset.indices.truncate(first_index);
            asset.meshlet_bounds.truncate(first_bound);
            asset.meshlets.truncate(first_meshlet);
            asset.details.truncate(first_level);
            continue;
        }
        let first_meshlet = stream_index(first_meshlet)?;
        asset.details.push(MeshDetailAsset {
            threshold: *threshold,
            lod: Some(MeshLodAsset {
                first_meshlet,
                meshlet_count: stream_index(asset.meshlets.len())? - first_meshlet,
                position_scale: scales.0,
                uv_scale: scales.1,
            }),
        });
    }
    let detail_count = stream_index(asset.details.len())? - first_detail;
    asset.meshes.push(MeshAsset {
        first_detail,
        detail_count,
    });
    Ok(())
}

fn push_level(
    asset: &mut ModelAsset,
    primitives: &[Primitive],
    surfaces: &[mesh::Surface],
    bounds: MeshBoundsAsset,
    default_material: Option<u32>,
    cone_weight: f32,
    scales: (f32, f32),
) -> Result<LevelOutcome, AssetProcessingError> {
    let mut ordered = primitives.iter().zip(surfaces).collect::<Vec<_>>();
    ordered.sort_by_key(|(primitive, _)| material_index(primitive, default_material));
    for (primitive, surface) in ordered {
        if mesh::has_surface(primitive) {
            let outcome = mesh::push(
                asset,
                surface,
                material_index(primitive, default_material),
                scales,
                bounds,
                cone_weight,
            )?;
            if matches!(outcome, LevelOutcome::Skipped) {
                return Ok(LevelOutcome::Skipped);
            }
        }
    }
    Ok(LevelOutcome::Packed)
}

pub(super) fn push_meshlet(
    asset: &mut ModelAsset,
    material_index: u32,
    bounds: MeshletAssetBounds,
    positions: &[GpuPackedStaticVertexPosition],
    attributes: &[GpuPackedStaticVertexAttributes],
    strip: &[u8],
) -> Result<(), AssetProcessingError> {
    assert_eq!(
        positions.len(),
        attributes.len(),
        "the position and attribute streams of a meshlet are not parallel"
    );
    let triangles = strip
        .len()
        .checked_sub(2)
        .expect("a meshlet strip holds at least one triangle");
    let first_vertex = stream_index(asset.positions.len())?;
    let first_index = stream_index(asset.indices.len())?;
    asset.positions.extend_from_slice(positions);
    asset.attributes.extend_from_slice(attributes);
    asset.indices.extend_from_slice(strip);
    asset.meshlets.push(MeshletAsset {
        first_vertex,
        first_index,
        triangle_count: u16::try_from(triangles)
            .expect("a meshlet strip holds at most 65535 triangles"),
        vertex_count: u16::try_from(positions.len())
            .expect("a meshlet window holds at most 65535 vertices"),
        material_index,
    });
    asset.meshlet_bounds.push(bounds);
    Ok(())
}

pub(super) fn push_collider(
    asset: &mut ModelAsset,
    content: &GeometryContent,
    geometry: GeometryIndex,
) -> Result<(), AssetProcessingError> {
    let first_collision_mesh = stream_index(asset.collision_meshes.len())?;
    for primitive in &content.geometry(geometry).primitives {
        let surface = mesh::Surface::new(primitive)?;
        if let Some(hull) = hull::hull(&surface) {
            push_hull(asset, &hull)?;
        }
    }
    let collision_mesh_count = stream_index(asset.collision_meshes.len())? - first_collision_mesh;
    asset.collision_groups.push(CollisionAssetGroup {
        first_collision_mesh,
        collision_mesh_count,
    });
    Ok(())
}

fn push_hull(asset: &mut ModelAsset, hull: &hull::Hull) -> Result<(), AssetProcessingError> {
    let first_collision_vertex = stream_index(asset.collision_vertices.len())?;
    let first_collision_index = stream_index(asset.collision_indices.len())?;
    asset
        .collision_vertices
        .extend(hull.vertices.iter().map(|position| CollisionVertex {
            position: *position,
        }));
    asset.collision_indices.extend_from_slice(&hull.indices);
    asset.collision_meshes.push(CollisionMeshAsset {
        first_collision_vertex,
        first_collision_index,
        collision_triangles: stream_index(hull.indices.len() / 3)?,
    });
    Ok(())
}

fn material_index(primitive: &Primitive, default: Option<u32>) -> u32 {
    match primitive.material {
        Some(material) => material.position(),
        None => default.expect("a primitive without a material draws with the default material"),
    }
}
