use std::{path::PathBuf, sync::Arc};

use assets_pipeline::{
    AssetImportError,
    content::{AudioImporter, ContentImporter},
};
use vfs::{MemorySource, Mount, MountPoint, Vfs, VfsPath};

fn writable_vfs() -> Vfs {
    let source = Arc::new(MemorySource::new());
    let mut builder = Vfs::builder("assets-pipeline-tests", "assets-pipeline").unwrap();
    builder
        .mount(Mount {
            point: MountPoint::new("/").unwrap(),
            sources: vec![source],
        })
        .unwrap();
    builder.build()
}

fn save(vfs: &Vfs, path: &str, data: Vec<u8>) -> VfsPath {
    let path = VfsPath::new(path).unwrap();
    vfs.save(&path, &data).unwrap();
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

    let vfs = writable_vfs();
    let path = save(&vfs, "/sound/tone.wav", fixture("tone_mono_44100.wav"));

    let error = AudioImporter::new(&vfs).import(&path).unwrap_err();

    assert!(matches!(error, AssetImportError::ToolNotPresent));
}
