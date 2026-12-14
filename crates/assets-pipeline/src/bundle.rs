// SPDX-License-Identifier: GPL-3.0-or-later

//! The Root Asset of a Bundle: the name that the game asks for, the source that
//! it comes from, and the processor and the Processor Settings that pack it.

use assets::AssetId;
use vfs::VfsPath;

use crate::{
    cook::{CookTask, Describe},
    dependency::source_id,
    processor::{Processor, ProcessorSettings},
};

/// One Root Asset of a Bundle: the name that the game asks for, the source that
/// it comes from, and the processor and the Processor Settings that pack it.
#[derive(Debug)]
pub struct RootAsset {
    name: String,
    source: VfsPath,
    processor: Processor,
    settings: ProcessorSettings,
    id: AssetId,
    script: VfsPath,
}

impl RootAsset {
    /// Builds a Root Asset from the processor and the Processor Settings that
    /// a declaration resolves to.
    pub(crate) fn new(
        name: String,
        source: VfsPath,
        processor: Processor,
        settings: ProcessorSettings,
        script: VfsPath,
    ) -> Self {
        let id = source_id(&source, &settings);
        Self {
            name,
            source,
            processor,
            settings,
            id,
            script,
        }
    }

    /// Returns the name that the game asks this Root Asset by.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the source file of the Root Asset.
    #[must_use]
    pub fn source(&self) -> &VfsPath {
        &self.source
    }

    /// Returns the processor that packs the Root Asset.
    #[must_use]
    pub fn processor(&self) -> &Processor {
        &self.processor
    }

    /// Returns the Processor Settings that the processor packs with.
    #[must_use]
    pub fn settings(&self) -> &ProcessorSettings {
        &self.settings
    }

    /// Returns the Asset Id of the Member that this Root Asset becomes.
    ///
    /// The Root Asset computes it once, from its source and its Processor
    /// Settings, so no caller derives it again.
    #[must_use]
    pub fn id(&self) -> AssetId {
        self.id
    }

    /// Returns the Task that cooks this Root Asset.
    ///
    /// A Root Asset is a source file, so its Task imports it in its load step and
    /// packs the Content that the import read in its pack step. The Task owns
    /// every fact that it describes, and it reads through the Vfs of the
    /// [`TaskContext`](crate::cook::TaskContext) that bakes it.
    #[must_use]
    pub fn task(&self) -> Box<dyn CookTask> {
        self.processor.task(
            &self.script,
            Describe {
                id: self.id,
                source: &self.source,
                subject: &self.name,
                processor: self.processor.name(),
                name: Some(&self.name),
            },
        )
    }
}
