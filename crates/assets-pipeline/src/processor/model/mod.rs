mod collection;
mod hull;
mod mesh;
mod meshlet;
mod pack;
mod payload;
mod plan;

use assets::file::Part;
use assets::{Asset, ModelAsset};

use crate::{
    AssetProcessingError,
    content::{GeometryContent, GeometryImporter, NodeIndex, ROOT_NAME},
    dependency::DependencyContext,
    processor::{ContentProcessor, Pack, PartError, Processor, pack_content},
};

pub(crate) use collection::part as collection_part;
pub use collection::{ModelCollectionProcessor, ModelCollectionSettings};

use super::settings::{
    FieldDefault, FieldDescriptor, FieldKind, SettingField, SettingValue, SettingsError,
    default_of, settings,
};

settings! {
    /// The Processor Settings of the Model Processor.
    #[derive(Debug, Clone, PartialEq)]
    ModelSettings("model") {
        /// The cone weight of meshoptimizer, from 0 through 1.
        cone_weight: float { min: 0.0, max: 1.0 } = 0.5,
        /// The name of the child of the unnamed root of the content to cook,
        /// which cooks that subtree alone.
        ///
        /// The name selects the child that carries it exactly, and, when no
        /// child carries it, the child whose base name is that name without its
        /// Threshold suffix. No name cooks the whole scene.
        root: text = required,
    }
}

/// Imports the source that `pack` names, and cooks its Geometry Content into the
/// part of an Asset File that holds it.
pub(crate) fn part(
    processor: &Processor,
    pack: Pack<'_>,
    dependencies: &mut DependencyContext,
) -> Result<Part, PartError> {
    let Processor::Model(processor) = processor else {
        unreachable!("the model entry holds a model processor")
    };
    geometry_part(pack, dependencies, |content, dependencies| {
        processor.process(content, dependencies)
    })
}

/// Imports the source that `pack` names, and cooks its Geometry Content with
/// `process` into the part of an Asset File that holds it.
///
/// Both processors of Geometry Content pack through this one function, so no
/// second path packs a Model.
pub(super) fn geometry_part<A: Asset>(
    pack: Pack<'_>,
    dependencies: &mut DependencyContext,
    process: impl FnOnce(GeometryContent, &mut DependencyContext) -> Result<A, AssetProcessingError>,
) -> Result<Part, PartError> {
    pack_content(
        &GeometryImporter::new(pack.vfs),
        pack,
        process,
        dependencies,
    )
}

/// Cooks one Model Asset from one Node of a source.
///
/// `root` becomes node 0 of the Model, and its children hang below it, so one
/// walk from node 0 reads the whole tree. Node 0 carries an identity transform:
/// the rotation and scale that `root` carries in the world space of the content
/// move onto its children and its translation is dropped, so the Model is
/// normalized to the origin and keeps the orientation and the size that it has
/// in the source. A child that carries a rotation below a non-uniform scale
/// cannot keep both, so that transform cooks lossily and the cook reports it.
///
/// The Model requests the image of every material that it holds, so its
/// materials reach their images without a table above it.
///
/// # Errors
///
/// Returns [`AssetProcessingError::Empty`] when `root` is the root of the
/// content and that root has no child, and [`AssetProcessingError::Dependency`]
/// when a dependency that the cook of an image requested does not hold.
///
/// # Panics
///
/// Panics when `root` is neither the root of `content` nor a child of it,
/// because only such a Node carries a world transform that its own transform
/// states.
pub(crate) fn cook(
    content: &GeometryContent,
    root: NodeIndex,
    cone_weight: f32,
    dependencies: &mut DependencyContext,
) -> Result<ModelAsset, AssetProcessingError> {
    assert!(
        root == content.root() || content.node(content.root()).children.contains(&root),
        "the root of a Model is the root of its content or a child of it"
    );
    if root == content.root() && content.node(root).children.is_empty() {
        log::error!("the source {} has no scene root", content.source());
        return Err(AssetProcessingError::Empty);
    }
    let mut asset = payload::empty();
    let default_material = payload::push_materials(&mut asset, content, dependencies)?;
    let model = plan::plan(content, root)?;
    payload::push(&mut asset, content, &model, default_material, cone_weight)?;
    Ok(asset)
}

/// Cooks the source of one Asset File into its Main Asset.
///
/// The processor holds the Processor Settings of the Model Processor, which name
/// the cone weight and, when a source sets it, the root to cook instead of the
/// whole scene. The Processor Registry builds it from those settings, so a
/// Content Config selects the root.
#[derive(Debug)]
pub struct ModelProcessor {
    settings: ModelSettings,
}

impl ModelProcessor {
    /// Creates a processor that cooks the content of a source with `settings`.
    ///
    /// A cone weight of 0.5 balances cone tightness against meshlet size: cull
    /// cones stay tight without splitting Detail Levels into more Meshlets.
    #[must_use]
    pub fn new(settings: ModelSettings) -> Self {
        Self { settings }
    }
}

impl ContentProcessor<GeometryContent, ModelAsset> for ModelProcessor {
    /// Cooks `content` into one Model Asset.
    ///
    /// Every image of a material is a dependency that the processor reads with
    /// the purpose that the slot of the material implies. An image inside the
    /// source file becomes a Subasset of this Asset File. A standalone image file
    /// becomes a ref to the Main Asset of its own file when its own settings hold
    /// that purpose, and a Subasset that this file packs otherwise, so a normal
    /// map is read as a normal map and not as the purpose that its config holds.
    ///
    /// # Errors
    ///
    /// Returns [`AssetProcessingError::UnknownRoot`] when no child of the
    /// unnamed root carries the name of the root to cook, neither exactly nor as
    /// a base name, and [`AssetProcessingError::AmbiguousRoot`] when two of them
    /// carry its base name and none carries it exactly.
    fn process(
        &self,
        content: GeometryContent,
        dependencies: &mut DependencyContext,
    ) -> Result<ModelAsset, AssetProcessingError> {
        let root = select(&content, self.settings.root.as_deref())?;
        cook(&content, root, self.settings.cone_weight, dependencies)
    }
}

/// Returns the Node of `content` that a root name selects.
///
/// No name and the name of the unnamed root select the unnamed root itself, so
/// both cook the whole scene. Another name selects the child of the unnamed root
/// that carries that node name. Only when no child carries it exactly does the
/// name select the child whose base name is that name, without its Threshold
/// suffix, and two such children make the name ambiguous.
fn select(
    content: &GeometryContent,
    root: Option<&str>,
) -> Result<NodeIndex, AssetProcessingError> {
    let Some(name) = root.filter(|name| *name != ROOT_NAME) else {
        return Ok(content.root());
    };
    let children = &content.node(content.root()).children;
    if let Some(&exact) = children
        .iter()
        .find(|&&child| content.node(child).name == name)
    {
        return Ok(exact);
    }
    let mut selected = None;
    for &child in children {
        if plan::name(content, child) != name {
            continue;
        }
        if selected.is_some() {
            log::error!(
                "two roots of the source {} carry the base name {name}",
                content.source()
            );
            return Err(AssetProcessingError::AmbiguousRoot {
                name: name.to_owned(),
            });
        }
        selected = Some(child);
    }
    selected.ok_or_else(|| {
        log::error!(
            "the source {} has no root that carries the base name {name}",
            content.source()
        );
        AssetProcessingError::UnknownRoot {
            name: name.to_owned(),
        }
    })
}

pub(super) enum LevelOutcome {
    Packed,
    Skipped,
}

pub(super) fn stream_index(value: usize) -> Result<u32, AssetProcessingError> {
    match u32::try_from(value) {
        Ok(index) => Ok(index),
        Err(_) => {
            log::error!("a stream index {value} does not fit in u32");
            Err(AssetProcessingError::Overflow)
        }
    }
}
