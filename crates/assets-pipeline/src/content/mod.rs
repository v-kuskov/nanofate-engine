pub mod frame;
pub mod geometry;
mod gltf;
mod image;
mod uri;

pub use geometry::*;
pub use gltf::GeometryImporter;
pub use image::*;

use vfs::VfsPath;

pub(crate) fn file_stem(source: &VfsPath) -> &str {
    let name = source
        .rsplit_once('/')
        .map_or(source.as_str(), |(_, name)| name);
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}
