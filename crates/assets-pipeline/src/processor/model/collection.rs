// SPDX-License-Identifier: GPL-3.0-or-later

//! The Model Collection Processor: the Models of one source as Model Assets,
//! and the collection that names them.

use std::{collections::BTreeSet, sync::Arc};

use assets::{ModelCollectionAsset, ModelCollectionEntry};

use crate::{
    AssetProcessingError,
    content::GeometryContent,
    dependency::{DependencyContext, Held, Request},
    processor::{ContentProcessor, Outcome, Pack, PartError, Processor},
};

use super::{ModelSettings, plan};
use crate::processor::settings::{
    FieldDefault, FieldDescriptor, FieldKind, SettingField, SettingValue, SettingsError,
    default_of, settings,
};

settings! {
    /// The Processor Settings of the Model Collection Processor.
    #[derive(Debug, Clone, Copy, PartialEq)]
    ModelCollectionSettings("model_collection") {
        /// The cone weight of meshoptimizer, which every Model of the
        /// collection cooks with.
        cone_weight: float { min: 0.0, max: 1.0 } = 0.5,
    }
}

/// Imports the source that `pack` names, and cooks the Models of its Geometry
/// Content into the Model Collection Asset that names them.
pub(crate) fn part(
    processor: &Processor,
    pack: Pack<'_>,
    dependencies: &mut DependencyContext,
) -> Result<Outcome, PartError> {
    let Processor::Collection(processor) = processor else {
        unreachable!("the collection entry holds a collection processor")
    };
    super::geometry_part(pack, dependencies, |content, dependencies| {
        processor.process(content, dependencies)
    })
}

/// Cooks the Models of one source into the collection that names them.
///
/// The processor holds the cone weight that every Model of the collection cooks
/// with. The Processor Registry builds it, so a Bundle Config selects it.
#[derive(Debug)]
pub struct ModelCollectionProcessor {
    settings: ModelCollectionSettings,
}

impl ModelCollectionProcessor {
    /// Creates a processor that cooks the Models of a source with `settings`.
    ///
    /// The cone weight is the one that
    /// [`ModelProcessor::new`](super::ModelProcessor::new) describes.
    #[must_use]
    pub fn new(settings: ModelCollectionSettings) -> Self {
        Self { settings }
    }
}

impl ContentProcessor<GeometryContent, ModelCollectionAsset> for ModelCollectionProcessor {
    /// Cooks one Model per child of the root of `content`, in source order.
    ///
    /// The root itself is never a Model of a collection, because it carries no
    /// geometry. A child whose base name repeats the name of an earlier child is
    /// dropped with a warning, so one source defect does not stop the cook, and
    /// every surviving child is requested as one Model Asset of this Bundle, under
    /// its own node name, so a repeated base name never makes the root of a
    /// Model ambiguous.
    ///
    /// The work ends when the list of names and refs is built: a ref is known
    /// the moment that the Model is requested. Packing the Models and the images
    /// that they read is the work of the Asset Cooker.
    ///
    /// # Errors
    ///
    /// Returns [`AssetProcessingError::Settings`] when the settings of a request
    /// for a Model do not build the processor that cooks it.
    fn process(
        &self,
        content: Arc<GeometryContent>,
        dependencies: &mut DependencyContext,
    ) -> Result<ModelCollectionAsset, AssetProcessingError> {
        let mut names = BTreeSet::new();
        let mut models = Vec::new();

        for &child in &content.node(content.root()).children {
            let name = plan::name(&content, child);
            if !names.insert(name.clone()) {
                log::warn!(
                    "two roots of the source {} carry the base name {name}, so the collection drops the later one",
                    content.source()
                );
                continue;
            }
            let settings = ModelSettings {
                cone_weight: self.settings.cone_weight,
                root: Some(content.node(child).name.clone()),
            };
            let reads = dependencies.reads();
            let model = dependencies.import(Request::Content(Held::model(
                &name,
                Arc::clone(&content),
                settings,
                reads,
            )))?;
            models.push(ModelCollectionEntry { name, model });
        }

        Ok(ModelCollectionAsset { models })
    }
}
