//! Writes the geometry payload.

use assets::{
    CollisionAssetGroup, CollisionMeshAsset, CollisionVertex, GeometryAsset,
    GpuPackedStaticVertexAttributes, GpuPackedStaticVertexPosition, ImageAssetId, ImageAssetPath,
    ImageAssetPurpose, ImageReference, MaterialAsset, MeshAsset, MeshBoundsAsset, MeshDetailAsset,
    MeshLodAsset, MeshletAsset, MeshletAssetBounds, ModelAsset, NodeAsset,
};

use super::{
    GeometryImportSettings, hull, mesh,
    model::{self, MeshPlan, ModelPlan},
    stream_index,
};
use crate::{
    Rejection,
    content::{
        Content, GeometryIndex, ImageData, ImageIndex, Material, Primitive,
        names::{default_material_name, file_stem},
    },
};

pub(super) fn empty() -> GeometryAsset {
    GeometryAsset {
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
        models: Vec::new(),
        model_names: Vec::new(),
    }
}

pub(super) fn push_materials(asset: &mut GeometryAsset, content: &Content) -> Option<u32> {
    for material in content.materials() {
        push_material(asset, content, material);
    }
    needs_default_material(content).then(|| {
        let index = stream_index(asset.materials.len());
        asset
            .material_names
            .push(default_material_name(file_stem(content.source())));
        asset.materials.push(default_material());
        index
    })
}

fn push_material(asset: &mut GeometryAsset, content: &Content, material: &Material) {
    asset.material_names.push(material.name.clone());
    asset.materials.push(MaterialAsset {
        base_color: material.base_color,
        metallic: material.metallic,
        roughness: material.roughness,
        emissive_color: material.emissive_color,
        emissive_power: material.emissive_power,
        base_color_map: image(content, material.base_color_map, ImageAssetPurpose::Texture),
        metallic_roughness_map: image(
            content,
            material.metallic_roughness_map,
            ImageAssetPurpose::NonColor,
        ),
        normal_map: image(content, material.normal_map, ImageAssetPurpose::Normal),
        occlusion_map: image(content, material.occlusion_map, ImageAssetPurpose::NonColor),
        emissive_map: image(content, material.emissive_map, ImageAssetPurpose::Texture),
    });
}

fn needs_default_material(content: &Content) -> bool {
    content
        .geometries()
        .iter()
        .flat_map(|geometry| &geometry.primitives)
        .any(|primitive| primitive.material.is_none())
}

fn image(
    content: &Content,
    index: Option<ImageIndex>,
    purpose: ImageAssetPurpose,
) -> Option<ImageAssetId> {
    let image = content.image(index?);
    let source = match &image.data {
        ImageData::Embedded(_) => ImageAssetPath::Embedded {
            source: content.source().clone(),
            image: ImageReference::Index(index?.position()),
        },
        ImageData::File(path) => ImageAssetPath::File(path.clone()),
    };
    Some(ImageAssetId::new(source, purpose).with_mips(true))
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

pub(super) fn push_model(
    asset: &mut GeometryAsset,
    content: &Content,
    model: &ModelPlan,
    default_material: Option<u32>,
    settings: &GeometryImportSettings,
) -> Result<(), Rejection> {
    let first_mesh = stream_index(asset.meshes.len());
    for mesh in &model.meshes {
        let record = push_mesh(asset, content, mesh, default_material, settings)?;
        asset.meshes.push(record);
    }
    let mesh_count = stream_index(asset.meshes.len()) - first_mesh;
    let first_collision_group = stream_index(asset.collision_groups.len());
    for geometry in &model.colliders {
        let record = push_collider(asset, content, *geometry)?;
        asset.collision_groups.push(record);
    }
    let collision_group_count = stream_index(asset.collision_groups.len()) - first_collision_group;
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
        let node = stream_index(position);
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
    asset.models.push(ModelAsset {
        roots: model.roots.clone(),
        nodes,
        transformations,
        node_names,
        node_meshes,
        node_colliders,
        first_mesh,
        mesh_count,
        first_collision_group,
        collision_group_count,
    });
    asset.model_names.push(model.name.clone());
    Ok(())
}

pub(super) fn push_mesh(
    asset: &mut GeometryAsset,
    content: &Content,
    mesh: &MeshPlan,
    default_material: Option<u32>,
    settings: &GeometryImportSettings,
) -> Result<MeshAsset, Rejection> {
    let levels = mesh
        .levels
        .iter()
        .map(|&(_, node)| {
            model::level_geometry(content, node)
                .primitives
                .iter()
                .map(mesh::Source::new)
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let level_sources = levels.iter().map(Vec::as_slice).collect::<Vec<_>>();
    let bounds = mesh::bounds(&level_sources);
    asset.bounds.push(bounds);
    let first_detail = stream_index(asset.details.len());
    for (level, sources) in levels.iter().enumerate() {
        let (threshold, node) = mesh.levels[level];
        if !sources.iter().any(mesh::Source::has_surface) {
            if level + 1 != mesh.levels.len() {
                return Err(Rejection::EmptyDetailLevel {
                    mesh: mesh.name.clone(),
                    threshold: threshold.get(),
                });
            }
            asset.details.push(MeshDetailAsset {
                threshold,
                lod: None,
            });
            continue;
        }
        let first_meshlet = stream_index(asset.meshlets.len());
        let primitives = &model::level_geometry(content, node).primitives;
        let (position_scale, uv_scale) = push_level(
            asset,
            primitives,
            sources,
            bounds,
            default_material,
            settings,
        )?;
        asset.details.push(MeshDetailAsset {
            threshold,
            lod: Some(MeshLodAsset {
                first_meshlet,
                meshlet_count: stream_index(asset.meshlets.len()) - first_meshlet,
                position_scale,
                uv_scale,
            }),
        });
    }
    let detail_count = stream_index(asset.details.len()) - first_detail;
    Ok(MeshAsset {
        first_detail,
        detail_count,
    })
}

fn push_level(
    asset: &mut GeometryAsset,
    primitives: &[Primitive],
    sources: &[mesh::Source],
    bounds: MeshBoundsAsset,
    default_material: Option<u32>,
    settings: &GeometryImportSettings,
) -> Result<(f32, f32), Rejection> {
    let (position_scale, uv_scale) = mesh::scales(sources)?;
    let mut ordered = primitives.iter().zip(sources).collect::<Vec<_>>();
    ordered.sort_by_key(|(primitive, _)| material_index(primitive, default_material));
    for (primitive, source) in ordered {
        if source.has_surface() {
            mesh::push(
                asset,
                source,
                material_index(primitive, default_material),
                position_scale,
                uv_scale,
                bounds,
                settings,
            )?;
        }
    }
    Ok((position_scale, uv_scale))
}

pub(super) fn push_meshlet(
    asset: &mut GeometryAsset,
    material_index: u32,
    bounds: MeshletAssetBounds,
    positions: &[GpuPackedStaticVertexPosition],
    attributes: &[GpuPackedStaticVertexAttributes],
    strip: &[u8],
) {
    assert_eq!(
        positions.len(),
        attributes.len(),
        "the position and attribute streams of a meshlet are not parallel"
    );
    let triangles = strip
        .len()
        .checked_sub(2)
        .expect("a meshlet strip holds at least one triangle");
    let first_vertex = stream_index(asset.positions.len());
    let first_index = stream_index(asset.indices.len());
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
}

pub(super) fn push_collider(
    asset: &mut GeometryAsset,
    content: &Content,
    geometry: GeometryIndex,
) -> Result<CollisionAssetGroup, Rejection> {
    let first_collision_mesh = stream_index(asset.collision_meshes.len());
    for primitive in &content.geometry(geometry).primitives {
        push_hull(asset, &hull::hull(&mesh::Source::new(primitive))?);
    }
    let collision_mesh_count = stream_index(asset.collision_meshes.len()) - first_collision_mesh;
    Ok(CollisionAssetGroup {
        first_collision_mesh,
        collision_mesh_count,
    })
}

fn push_hull(asset: &mut GeometryAsset, hull: &hull::Hull) {
    let first_collision_vertex = stream_index(asset.collision_vertices.len());
    let first_collision_index = stream_index(asset.collision_indices.len());
    asset
        .collision_vertices
        .extend(hull.vertices.iter().map(|position| CollisionVertex {
            position: *position,
        }));
    asset.collision_indices.extend_from_slice(&hull.indices);
    asset.collision_meshes.push(CollisionMeshAsset {
        first_collision_vertex,
        first_collision_index,
        collision_triangles: stream_index(hull.indices.len() / 3),
    });
}

fn material_index(primitive: &Primitive, default: Option<u32>) -> u32 {
    match primitive.material {
        Some(material) => material.position(),
        None => default.expect("a primitive without a material draws with the default material"),
    }
}
