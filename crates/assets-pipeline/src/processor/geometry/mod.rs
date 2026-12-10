mod hull;
mod mesh;
mod meshlet;
mod model;
mod pack;
mod payload;

use assets::GeometryAsset;
use assets::file::Part;

use crate::{
    AssetProcessingError,
    content::{GeometryContent, GeometryImporter},
    dependency::DependencyContext,
    processor::{ContentProcessor, Pack, PartError, Processor, pack_content},
};

use super::settings::{
    FieldDefault, FieldDescriptor, FieldKind, SettingField, SettingValue, SettingsError,
    default_of, settings,
};

settings! {
    /// The Processor Settings of the geometry processor.
    #[derive(Debug, Clone, Copy, PartialEq)]
    GeometrySettings("geometry") {
        /// The cone weight of meshoptimizer, from 0 through 1.
        cone_weight: float { min: 0.0, max: 1.0 } = 0.5,
    }
}

/// Imports the source that `pack` names, and packs its Geometry Content into
/// the part of an Asset File that holds it.
pub(crate) fn part(
    processor: &Processor,
    pack: Pack<'_>,
    dependencies: &mut DependencyContext,
) -> Result<Part, PartError> {
    let Processor::Geometry(processor) = processor else {
        unreachable!("the geometry entry holds a geometry processor")
    };
    pack_content(
        &GeometryImporter::new(pack.vfs),
        pack,
        |content, dependencies| processor.process(content, dependencies),
        dependencies,
    )
}

/// Packs geometry content into one payload.
///
/// The processor builds the material table, then one model per child of the
/// root node of the content. It welds duplicate vertices, generates tangents,
/// optimizes the triangle order, and splits every detail level into meshlets of
/// one triangle strip. It trusts its input: content it cannot pack is skipped and
/// reported, and the rest of the content is packed.
#[derive(Debug)]
pub struct GeometryProcessor {
    settings: GeometrySettings,
}

impl GeometryProcessor {
    /// Creates a processor that packs Geometry Content with `settings`.
    ///
    /// A cone weight of 0.5 balances cone tightness against meshlet size: cull
    /// cones stay tight without splitting detail levels into more meshlets.
    #[must_use]
    pub fn new(settings: GeometrySettings) -> Self {
        Self { settings }
    }
}

impl ContentProcessor<GeometryContent, GeometryAsset> for GeometryProcessor {
    /// Packs `content` into one payload.
    ///
    /// Every image of a material is a dependency that the processor reads with
    /// the purpose that the slot of the material implies. An image inside the
    /// source file becomes a Subasset of this Asset File. A standalone image file
    /// becomes a ref to the Main Asset of its own file when its own settings hold
    /// that purpose, and a Subasset that this file packs otherwise, so a normal
    /// map is read as a normal map and not as the purpose that its config holds.
    fn process(
        &self,
        content: GeometryContent,
        dependencies: &mut DependencyContext,
    ) -> Result<GeometryAsset, AssetProcessingError> {
        let mut asset = payload::empty();
        let default_material = payload::push_materials(&mut asset, &content, dependencies)?;
        let roots = &content.node(content.root()).children;
        let mut names: Vec<String> = Vec::with_capacity(roots.len());
        for &root in roots {
            let name = model::name(&content, root);
            if names.contains(&name) {
                log::warn!("a model named {name} is skipped as a duplicate");
                continue;
            }
            names.push(name);
            let model = model::plan(&content, root)?;
            payload::push_model(
                &mut asset,
                &content,
                &model,
                default_material,
                self.settings.cone_weight,
            )?;
        }
        Ok(asset)
    }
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
