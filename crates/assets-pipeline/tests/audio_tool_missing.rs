use std::{num::NonZeroUsize, path::PathBuf, sync::Arc};

use assets_pipeline::{
    AssetImportError,
    content::{AudioImporter, ContentImporter},
};
use async_pool::Executor;
use bytes::Bytes;
use vfs::{MemorySource, Mount, MountPoint, Vfs, VfsPath};

fn writable_vfs() -> (Vfs, Executor) {
    let source = Arc::new(MemorySource::new());
    let mut builder = Vfs::builder(Executor::new(NonZeroUsize::new(2).unwrap()));
    builder
        .mount(Mount {
            point: MountPoint::new("/").unwrap(),
            source,
            priority: 0,
            writable: true,
        })
        .unwrap();
    (
        builder.build(),
        Executor::new(NonZeroUsize::new(1).unwrap()),
    )
}

fn save(vfs: &Vfs, io: &Executor, path: &str, data: Vec<u8>) -> VfsPath {
    let path = VfsPath::new(path).unwrap();
    io.block_on(vfs.save(&path, Bytes::from(data))).unwrap();
    path
}

fn fixture(name: &str) -> Vec<u8> {
    let path = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .join("data/sound")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
}

#[test]
fn a_media_tool_that_cannot_start_reports_tool_not_present() {
    // This binary holds no other test, so clearing the search path cannot
    // change what another test observes.
    unsafe { std::env::set_var("PATH", "") };

    let (vfs, io) = writable_vfs();
    let path = save(&vfs, &io, "/sound/tone.wav", fixture("tone_mono_44100.wav"));

    let error = AudioImporter::new(&vfs).import(&path).unwrap_err();

    assert!(matches!(error, AssetImportError::ToolNotPresent));
}
