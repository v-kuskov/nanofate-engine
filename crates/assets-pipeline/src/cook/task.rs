// SPDX-License-Identifier: GPL-3.0-or-later

//! One asset to cook: what a Task says about it, and the one step that bakes it.
//!
//! A Task is a value that describes one Member and packs it. The sequence that a
//! bake runs is the provided [`CookTask::bake`], so no implementation can restate
//! it: the Task loads what it needs, the cook asks the Bundle Record whether the
//! Member is Current, the Task packs, and the cook stamps the name that the Part
//! carries.

use std::{
    fmt,
    marker::PhantomData,
    sync::{Arc, OnceLock},
};

use assets::{Asset, AssetId, file::Part};
use vfs::{Vfs, VfsPath};

use crate::{
    AssetImportError,
    content::{Content, Reads},
    dependency::DependencyContext,
    processor::{ContentProcessor, PartError, ProcessorRegistry},
};

use super::CookError;

/// What one Task says about the asset it cooks.
#[derive(Debug)]
pub struct Describe<'a> {
    /// The Asset Id of the Member that the Task packs.
    pub id: AssetId,
    /// The file that a failure names.
    pub source: &'a VfsPath,
    /// The image or the Model that a failure names.
    pub subject: &'a str,
    /// The name that a Bundle Config selects the processor by.
    pub processor: &'static str,
    /// The name that the Part carries.
    pub name: Option<&'a str>,
}

/// One asset to cook.
///
/// A Task answers what it is, and how it packs itself. The cook runs the whole
/// sequence through [`Self::bake`], so a Task that packs a Member answers
/// [`Self::describe`] and [`Self::pack`] alone.
pub trait CookTask: Send {
    /// Returns what this Task says about the asset that it cooks.
    fn describe(&self) -> Describe<'_>;

    /// Reads what [`Self::pack`] needs, and records every file that it read.
    ///
    /// The files of the Read Set decide whether the next cook of this Member is
    /// Current, so a Task that reads a file records it here.
    ///
    /// # Errors
    ///
    /// Returns the [CookError] of a read that fails.
    fn load(&self, _context: &mut TaskContext<'_>) -> Result<(), CookError> {
        Ok(())
    }

    /// Produces the Part of the Member, or reports that the Member is Current.
    ///
    /// # Errors
    ///
    /// Returns the [CookError] of a source that does not import, of a processor
    /// that produces no asset, or of an asset that does not pack.
    fn pack(&self, context: &mut TaskContext<'_>) -> Result<Baked, CookError>;

    /// Runs the whole sequence: load, ask the Bundle Record whether the Member is
    /// Current, pack, and stamp the name that [`Self::describe`] carries onto the
    /// Part.
    ///
    /// A Member that the Bundle Record holds as Current writes no bytes and never
    /// reaches its pack step.
    ///
    /// # Errors
    ///
    /// Returns the [CookError] of the step that failed.
    fn bake(&self, context: &mut TaskContext<'_>) -> Result<Baked, CookError> {
        let describe = self.describe();
        self.load(context)?;

        // The keep decision is the cook's and not the processor's, so a Task
        // cannot keep a stale Member by forgetting the order.
        //
        // The load runs before this check, so the Read Set of a Member holds every
        // file that its import read when the Bundle Record answers. A Task that
        // imported inside its pack step would read no file for a Current Member,
        // and the record would key that Member by its source alone.
        if context.dependencies().keeps() {
            return Ok(Baked::Current);
        }

        Ok(match self.pack(context)? {
            Baked::Packed(part) => Baked::Packed(match describe.name {
                Some(name) => part.with_name(name),
                None => part,
            }),
            Baked::Current => Baked::Current,
        })
    }
}

/// What one bake answers.
pub enum Baked {
    /// The Task packed the Part of its Member.
    Packed(Part),
    /// The Bundle Record holds the Member as Current, so the cook writes no bytes
    /// for it.
    Current,
}

impl fmt::Debug for Baked {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Packed(part) => formatter.debug_tuple("Packed").field(part).finish(),
            Self::Current => formatter.write_str("Current"),
        }
    }
}

/// What one Task talks to while it bakes.
///
/// The context owns the Tasks that the bake asked for, so a Task that asks for a
/// Member keeps no handle of its own and reaches no other Task's list.
pub struct TaskContext<'a> {
    dependencies: DependencyContext,
    asked: Vec<Box<dyn CookTask>>,
    vfs: &'a Vfs,
    registry: &'a ProcessorRegistry,
}

impl fmt::Debug for TaskContext<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TaskContext")
            .field("source", self.dependencies.source())
            .field("asked", &self.asked.len())
            .finish_non_exhaustive()
    }
}

impl<'a> TaskContext<'a> {
    /// Returns the context of the Task that packs the Member of `dependencies`,
    /// which reads through `vfs` and constructs its processor from `registry`.
    pub(super) fn new(
        dependencies: DependencyContext,
        vfs: &'a Vfs,
        registry: &'a ProcessorRegistry,
    ) -> Self {
        Self {
            dependencies,
            asked: Vec::new(),
            vfs,
            registry,
        }
    }

    /// Returns the Dependency Context of the Member that this Task packs, which
    /// holds the Read Set and the request set of its Bundle.
    pub fn dependencies(&mut self) -> &mut DependencyContext {
        &mut self.dependencies
    }

    /// Returns the virtual file system that the Task reads through.
    pub fn vfs(&self) -> &'a Vfs {
        self.vfs
    }

    /// Returns the Processor Registry that names the processor of the Task.
    pub fn registry(&self) -> &'a ProcessorRegistry {
        self.registry
    }

    /// Records a Task that this bake asked for.
    ///
    /// The cook queues the Task in the next wave, so a Task that asks for a Member
    /// reads it in the wave after its own and never waits for it.
    pub fn ask(&mut self, task: Box<dyn CookTask>) {
        self.asked.push(task);
    }

    /// Returns the Tasks that this bake asked for, in the order that it asked.
    ///
    /// The cook takes them whether the bake settled or failed, so a Task that asks
    /// for three Members and then fails still queues those three.
    pub fn take_asked(self) -> Vec<Box<dyn CookTask>> {
        self.asked
    }
}

/// Reads the source of one Member through the Vfs of the context, and records
/// every file that it reads.
pub(crate) type Import<C> = fn(&Vfs, &VfsPath, &Reads) -> Result<C, AssetImportError>;

/// The Task that cooks a source Member: it imports the source into its Content,
/// and packs the Asset that the processor makes of that Content.
///
/// The Task owns everything that it describes, so a wave holds it after the
/// request that named it has fallen. The Vfs comes from [`TaskContext`], so the
/// Task holds no borrow of the cook and needs no lifetime.
///
/// The import runs in [`CookTask::load`], which the cook runs before it asks the
/// Bundle Record whether the Member is Current, so the Read Set of the Member
/// holds every file that the import read when that question is answered. A Task
/// that imported inside [`CookTask::pack`] would read no file for a Current
/// Member, and the Bundle Record would key that Member by its source alone.
pub(crate) struct SourceTask<C, A, P>
where
    C: Content,
    A: Asset,
    P: ContentProcessor<C, A>,
{
    /// The import that reads the source of the Member.
    import: Import<C>,
    /// The processor that packs the Content of the Member.
    processor: P,
    /// The Bundle Config that declares the Member, which a failure names.
    config: VfsPath,
    /// The Asset Id of the Member.
    id: AssetId,
    /// The source file that the Task imports.
    source: VfsPath,
    /// The image or the Model that a failure names.
    subject: String,
    /// The name that a Bundle Config selects the processor by.
    processor_name: &'static str,
    /// The name that the Part carries.
    name: Option<String>,
    /// The Content that the import read, which the pack packs.
    ///
    /// Both steps take `&self`, so the Content that the import keeps reaches the
    /// pack through this cell. The cook runs one bake per Task, so it fills once.
    content: OnceLock<Arc<C>>,
    /// The Asset that the processor writes, which the Content does not name.
    asset: PhantomData<fn() -> A>,
}

impl<C, A, P> SourceTask<C, A, P>
where
    C: Content,
    A: Asset,
    P: ContentProcessor<C, A>,
{
    /// Creates the Task that imports the source of `describe` through `import`
    /// and packs the Content that it reads with `processor`, which a failure
    /// names with the Bundle Config `config`.
    ///
    /// The Task copies every fact of `describe`, so the value that named the
    /// Member may fall as soon as this call returns.
    pub(crate) fn new(
        import: Import<C>,
        processor: P,
        config: VfsPath,
        describe: Describe<'_>,
    ) -> Self {
        Self {
            import,
            processor,
            config,
            id: describe.id,
            source: describe.source.clone(),
            subject: describe.subject.to_owned(),
            processor_name: describe.processor,
            name: describe.name.map(str::to_owned),
            content: OnceLock::new(),
            asset: PhantomData,
        }
    }
}

impl<C, A, P> CookTask for SourceTask<C, A, P>
where
    C: Content + Send + Sync,
    A: Asset,
    P: ContentProcessor<C, A> + Send + Sync,
{
    fn describe(&self) -> Describe<'_> {
        Describe {
            id: self.id,
            source: &self.source,
            subject: &self.subject,
            processor: self.processor_name,
            name: self.name.as_deref(),
        }
    }

    fn load(&self, context: &mut TaskContext<'_>) -> Result<(), CookError> {
        let source = &self.source;
        let reads = context.dependencies().reads();
        let content = (self.import)(context.vfs(), source, &reads)
            .map_err(|error| part_error(source, &self.config, PartError::Import(error)))?;
        if self.content.set(Arc::new(content)).is_err() {
            unreachable!("the cook loads the Content of a Member once, and packs it once");
        }
        Ok(())
    }

    fn pack(&self, context: &mut TaskContext<'_>) -> Result<Baked, CookError> {
        let source = &self.source;
        let content = self
            .content
            .get()
            .expect("the cook loads the Content of a Member before it packs it");
        let asset = self
            .processor
            .process(Arc::clone(content), context.dependencies())
            .map_err(|error| part_error(source, &self.config, PartError::Process(error)))?;
        let part = context
            .dependencies()
            .mode()
            .part(&asset)
            .map_err(|error| part_error(source, &self.config, PartError::Pack(error)))?;

        Ok(Baked::Packed(part))
    }
}

/// The Task that cooks Content that the asking processor already holds: a Model
/// that a processor cooked from a source it imported, and an image that it
/// decoded from the bytes of that source.
///
/// The Task packs the Content at once, because the import that read it ran in
/// the wave of the Task that asked for it. It reads no file in
/// [`CookTask::load`], except for the Read Set of the import that produced the
/// Content, which it extends into the Read Set of the Member, so a file that the
/// Content came from still packs the Member again when it changes. A Task that
/// carries no Read Set, which is the Task of an image, does nothing there.
pub(crate) struct HeldTask<C, A, P>
where
    C: Content,
    A: Asset,
    P: ContentProcessor<C, A>,
{
    /// The Content that the asking processor already produced.
    content: Arc<C>,
    /// The processor that packs the Content.
    processor: P,
    /// The Read Set of the import that produced the Content, which the Content
    /// of a Model carries and the Content of an image does not.
    reads: Option<Arc<Reads>>,
    /// The Bundle Config that declares the Member, which a failure names.
    config: VfsPath,
    /// The Asset Id of the Member.
    id: AssetId,
    /// The file that a failure names.
    source: VfsPath,
    /// The image or the Model that a failure names.
    subject: String,
    /// The name that a Bundle Config selects the processor by.
    processor_name: &'static str,
    /// The name that the Part carries.
    name: Option<String>,
    /// The Asset that the processor writes, which the Content does not name.
    asset: PhantomData<fn() -> A>,
}

impl<C, A, P> HeldTask<C, A, P>
where
    C: Content,
    A: Asset,
    P: ContentProcessor<C, A>,
{
    /// Creates the Task that packs `content` with `processor`, which a failure
    /// names with the Bundle Config `config`.
    ///
    /// `reads` is the Read Set of the import that produced `content`, which a
    /// Model carries and an image does not.
    ///
    /// The Task copies every fact of `describe`, so the value that named the
    /// Member may fall as soon as this call returns.
    pub(crate) fn new(
        content: Arc<C>,
        processor: P,
        reads: Option<Arc<Reads>>,
        config: VfsPath,
        describe: Describe<'_>,
    ) -> Self {
        Self {
            content,
            processor,
            reads,
            config,
            id: describe.id,
            source: describe.source.clone(),
            subject: describe.subject.to_owned(),
            processor_name: describe.processor,
            name: describe.name.map(str::to_owned),
            asset: PhantomData,
        }
    }
}

impl<C, A, P> CookTask for HeldTask<C, A, P>
where
    C: Content + Send + Sync,
    A: Asset,
    P: ContentProcessor<C, A> + Send + Sync,
{
    fn describe(&self) -> Describe<'_> {
        Describe {
            id: self.id,
            source: &self.source,
            subject: &self.subject,
            processor: self.processor_name,
            name: self.name.as_deref(),
        }
    }

    fn load(&self, context: &mut TaskContext<'_>) -> Result<(), CookError> {
        if let Some(reads) = &self.reads {
            context.dependencies().reads().extend(reads);
        }
        Ok(())
    }

    fn pack(&self, context: &mut TaskContext<'_>) -> Result<Baked, CookError> {
        let source = &self.source;
        let asset = self
            .processor
            .process(Arc::clone(&self.content), context.dependencies())
            .map_err(|error| CookError::Request {
                source: source.clone(),
                config: self.config.clone(),
                name: self.subject.clone(),
                processor: self.processor_name,
                error: Box::new(error),
            })?;
        let part = context
            .dependencies()
            .mode()
            .part(&asset)
            .map_err(|error| CookError::Pack {
                source: source.clone(),
                config: self.config.clone(),
                error,
            })?;

        Ok(Baked::Packed(part))
    }
}

/// Returns the reason that the source did not become a part of its Bundle, naming
/// the source and the Bundle Config that declares it.
pub(crate) fn part_error(source: &VfsPath, config: &VfsPath, error: PartError) -> CookError {
    match error {
        PartError::Import(error) => CookError::Import {
            source: source.clone(),
            config: config.clone(),
            error,
        },
        PartError::Process(error) => CookError::Process {
            source: source.clone(),
            config: config.clone(),
            error,
        },
        PartError::Pack(error) => CookError::Pack {
            source: source.clone(),
            config: config.clone(),
            error,
        },
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, sync::Arc};

    use assets::{AssetId, ModelCollectionAsset, file::Part};
    use vfs::{DirSource, Mount, MountPoint, Vfs, VfsPath};

    use super::{Baked, CookTask, Describe, TaskContext};
    use crate::{
        cook::{CookError, CookMode, Record, record::Header},
        dependency::DependencyContext,
        processor::{ImageSettings, ProcessorRegistry},
    };

    /// A VFS whose root is the physical directory of `directory`.
    ///
    /// The Bundle Record of a Debug Bundle is a database that a library opens
    /// itself, so the cook reaches it through a physical directory and not through
    /// an in-memory source.
    fn directory_vfs(directory: &tempfile::TempDir) -> Arc<Vfs> {
        let source = DirSource::writable(directory.path()).expect("the directory opens");
        let mut builder =
            Vfs::builder("assets-pipeline-tests", "assets-pipeline").expect("the builder holds");
        builder.mount(Mount {
            point: MountPoint::new("/").expect("the mount point holds"),
            sources: vec![Arc::new(source)],
        });
        Arc::new(builder.build())
    }

    /// Returns the payload that a test packs.
    fn part() -> Part {
        Part::new(&ModelCollectionAsset { models: Vec::new() }).expect("the payload packs")
    }

    /// Returns the Bundle Record that holds the Member of `id` as Current, packed
    /// from `source`.
    fn current_record(vfs: &Arc<Vfs>, debug: &VfsPath, id: AssetId, source: &VfsPath) -> Record {
        let record =
            Record::open(vfs, debug, Header::of(CookMode::Debug)).expect("the record opens");
        record.mark_dirty();
        record.packed(id, &part(), [source]);
        record.commit();
        Record::open(vfs, debug, Header::of(CookMode::Debug)).expect("the record opens again")
    }

    /// A Task that counts its packs and packs one payload.
    struct Stub<'a> {
        id: AssetId,
        source: &'a VfsPath,
        packs: Cell<usize>,
    }

    impl CookTask for Stub<'_> {
        fn describe(&self) -> Describe<'_> {
            Describe {
                id: self.id,
                source: self.source,
                subject: "stub",
                processor: ImageSettings::NAME,
                name: Some("stub"),
            }
        }

        fn pack(&self, _context: &mut TaskContext<'_>) -> Result<Baked, CookError> {
            self.packs.set(self.packs.get() + 1);
            Ok(Baked::Packed(part()))
        }
    }

    #[test]
    fn a_member_that_the_record_does_not_hold_packs_once_and_carries_its_name() {
        let directory = tempfile::tempdir().expect("the directory holds");
        let vfs = directory_vfs(&directory);
        let source = VfsPath::new("/content/hero.gltf").expect("the path holds");
        vfs.save(&source, b"the source").expect("the source saves");
        let id = AssetId::of(&[b"hero"]);

        let registry = ProcessorRegistry::new();
        let dependencies = DependencyContext::new(source.clone(), id);
        let mut context = TaskContext::new(dependencies, &vfs, &registry);
        let stub = Stub {
            id,
            source: &source,
            packs: Cell::new(0),
        };

        let baked = stub.bake(&mut context).expect("the Member bakes");

        let Baked::Packed(part) = baked else {
            panic!("a Member that no record holds packs");
        };
        assert_eq!(
            part.name(),
            Some("stub"),
            "the Part carries the name that the Task describes"
        );
        assert_eq!(stub.packs.get(), 1, "the Task packs the Member once");
    }

    #[test]
    fn a_current_member_never_reaches_its_pack_step() {
        let directory = tempfile::tempdir().expect("the directory holds");
        let vfs = directory_vfs(&directory);
        let source = VfsPath::new("/content/hero.gltf").expect("the path holds");
        vfs.save(&source, b"the source").expect("the source saves");
        let id = AssetId::of(&[b"hero"]);
        let debug = VfsPath::new("/assets/level").expect("the path holds");
        vfs.create_dir(&debug)
            .expect("the Debug Bundle directory creates");
        let asset = VfsPath::new(format!("/assets/level/{id}")).expect("the path holds");
        vfs.save(&asset, b"the asset")
            .expect("the Debug Mode Asset saves");

        let record = current_record(&vfs, &debug, id, &source);
        let registry = ProcessorRegistry::new();
        let dependencies = DependencyContext::new(source.clone(), id).with_record(Arc::new(record));
        let mut context = TaskContext::new(dependencies, &vfs, &registry);
        let stub = Stub {
            id,
            source: &source,
            packs: Cell::new(0),
        };

        let baked = stub.bake(&mut context).expect("the Member bakes");

        assert!(
            matches!(baked, Baked::Current),
            "a Member that the record holds as Current is Current"
        );
        assert_eq!(
            stub.packs.get(),
            0,
            "a Current Member never reaches its pack step"
        );
    }
}
