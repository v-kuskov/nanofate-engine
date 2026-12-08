use vfs::{Vfs, VfsPath};

use crate::AssetImportError;

use super::{Content, ContentImporter};

/// Loads shader content from a shader source file through a [`Vfs`].
pub struct ShaderImporter<'vfs> {
    vfs: &'vfs Vfs,
}

impl<'vfs> ShaderImporter<'vfs> {
    /// Creates an importer that reads through `vfs`.
    #[must_use]
    pub fn new(vfs: &'vfs Vfs) -> Self {
        Self { vfs }
    }
}

impl ContentImporter<ShaderContent> for ShaderImporter<'_> {
    fn import(&self, source: &VfsPath) -> Result<ShaderContent, AssetImportError> {
        let bytes = self.vfs.load_sync(source)?;
        let text = std::str::from_utf8(&bytes).map_err(|error| {
            log::error!("shader source is not UTF-8: {error}");
            AssetImportError::Unreadable
        })?;

        Ok(ShaderContent::new(
            text.strip_prefix('\u{feff}').unwrap_or(text),
        ))
    }
}

/// The text of one shader, as the compiler reads it.
#[derive(Debug)]
#[allow(dead_code)]
pub struct ShaderContent {
    source: String,
}

impl Content for ShaderContent {}

impl ShaderContent {
    /// Creates content that carries `source`.
    #[must_use]
    pub fn new(source: impl Into<String>) -> Self {
        Self {
            source: source.into(),
        }
    }

    #[allow(dead_code)]
    pub(crate) fn source(&self) -> &str {
        &self.source
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;
    use std::sync::Arc;

    use async_pool::Executor;
    use bytes::Bytes;
    use vfs::{MemorySource, Mount, MountPoint, Vfs, VfsPath};

    use crate::AssetImportError;
    use crate::content::ContentImporter;

    use super::{ShaderContent, ShaderImporter};

    fn vfs() -> Vfs {
        let source = Arc::new(MemorySource::new());
        let mut builder = Vfs::builder(Executor::new(NonZeroUsize::new(1).unwrap()));
        builder
            .mount(Mount {
                point: MountPoint::new("/").unwrap(),
                source,
                priority: 0,
                writable: true,
            })
            .unwrap();
        builder.build()
    }

    fn save(vfs: &Vfs, path: &str, data: &[u8]) -> VfsPath {
        let path = VfsPath::new(path).unwrap();
        vfs.save_sync(&path, Bytes::from(data.to_vec())).unwrap();
        path
    }

    #[test]
    fn shader_source_imports_through_the_vfs() {
        let vfs = vfs();
        let text = "[shader(\"fragment\")]\nfloat4 main() : SV_Target { return 0; }\n";
        let path = save(&vfs, "/shaders/main.slang", text.as_bytes());

        let content = ShaderImporter::new(&vfs).import(&path).unwrap();

        assert_eq!(content.source(), text);
    }

    #[test]
    fn one_byte_order_mark_is_removed() {
        let vfs = vfs();
        let path = save(
            &vfs,
            "/shaders/main.slang",
            "\u{feff}float4 main() : SV_Target { return 0; }\n".as_bytes(),
        );

        let content = ShaderImporter::new(&vfs).import(&path).unwrap();

        assert_eq!(
            content.source(),
            "float4 main() : SV_Target { return 0; }\n"
        );
    }

    #[test]
    fn only_one_byte_order_mark_is_removed() {
        let vfs = vfs();
        let path = save(
            &vfs,
            "/shaders/main.slang",
            "\u{feff}\u{feff}text".as_bytes(),
        );

        let content = ShaderImporter::new(&vfs).import(&path).unwrap();

        assert_eq!(content.source(), "\u{feff}text");
    }

    #[test]
    fn a_source_the_vfs_cannot_read_reports_the_vfs_kind() {
        let vfs = vfs();
        let path = VfsPath::new("/shaders/missing.slang").unwrap();

        let error = ShaderImporter::new(&vfs).import(&path).unwrap_err();

        assert!(matches!(error, AssetImportError::Vfs(_)));
    }

    #[test]
    fn source_that_is_not_utf8_reports_unreadable() {
        let vfs = vfs();
        let path = save(&vfs, "/shaders/main.slang", &[b'f', 0xff, 0xfe]);

        let error = ShaderImporter::new(&vfs).import(&path).unwrap_err();

        assert!(matches!(error, AssetImportError::Unreadable));
    }

    #[test]
    fn content_built_in_code_carries_its_text() {
        let content = ShaderContent::new("float4 main() : SV_Target { return 0; }\n");

        assert_eq!(
            content.source(),
            "float4 main() : SV_Target { return 0; }\n"
        );
    }
}
