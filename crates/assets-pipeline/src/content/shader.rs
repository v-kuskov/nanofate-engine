// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;
use std::fmt;
use std::fmt::Write as _;

use std::io;

use vfs::{Vfs, VfsPath};

use crate::AssetImportError;

use super::include::{Chunk, Reader, expand};
use super::{Content, ContentImporter, Reads};

/// Loads shader content from a shader source file through a [`Vfs`].
pub struct ShaderImporter<'vfs> {
    vfs: &'vfs Vfs,
}

impl<'vfs> fmt::Debug for ShaderImporter<'vfs> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ShaderImporter")
            .finish_non_exhaustive()
    }
}

impl<'vfs> ShaderImporter<'vfs> {
    /// Creates an importer that reads through `vfs`.
    #[must_use]
    pub fn new(vfs: &'vfs Vfs) -> Self {
        Self { vfs }
    }
}

impl ContentImporter<ShaderContent> for ShaderImporter<'_> {
    fn import_recording(
        &self,
        source: &VfsPath,
        reads: &Reads,
    ) -> Result<ShaderContent, AssetImportError> {
        let bytes = self.vfs.load(source)?;
        reads.record(source);
        let text = decode(source.as_str(), &bytes)?;
        let root = Chunk {
            path: source.as_str().to_owned(),
            text: text.strip_prefix('\u{feff}').unwrap_or(text).to_owned(),
            first_line: 1,
        };
        let mut reader = VfsReader::new(self.vfs, &root, reads);

        Ok(ShaderContent::new(merge(expand(root, &mut reader)?)))
    }
}

/// Reads shader sources through the VFS and caches their text by resolved path.
struct VfsReader<'vfs> {
    vfs: &'vfs Vfs,
    reads: &'vfs Reads,
    cache: BTreeMap<String, String>,
}

impl<'vfs> VfsReader<'vfs> {
    fn new(vfs: &'vfs Vfs, root: &Chunk, reads: &'vfs Reads) -> Self {
        let mut cache = BTreeMap::new();
        cache.insert(root.path.clone(), root.text.clone());
        Self { vfs, reads, cache }
    }
}

impl Reader for VfsReader<'_> {
    fn read(&mut self, from: &str, name: &str) -> Result<Chunk, AssetImportError> {
        let path = resolve(from, name)?;
        let key = path.as_str().to_owned();
        if let Some(text) = self.cache.get(&key) {
            return Ok(Chunk {
                path: key,
                text: text.clone(),
                first_line: 1,
            });
        }

        let bytes = match self.vfs.load(&path) {
            Ok(bytes) => bytes,
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::IsADirectory
                ) =>
            {
                return Err(AssetImportError::MissingData);
            }
            Err(error) => return Err(AssetImportError::Io(error)),
        };
        let text = decode(&key, &bytes)?;
        let text = text.strip_prefix('\u{feff}').unwrap_or(text).to_owned();
        self.reads.record(&path);
        self.cache.insert(key.clone(), text.clone());

        Ok(Chunk {
            path: key,
            text,
            first_line: 1,
        })
    }
}

fn decode<'bytes>(path: &str, bytes: &'bytes [u8]) -> Result<&'bytes str, AssetImportError> {
    std::str::from_utf8(bytes).map_err(|error| {
        log::error!("{path}: shader source is not UTF-8: {error}");
        AssetImportError::Unreadable
    })
}

fn resolve(from: &str, name: &str) -> Result<VfsPath, AssetImportError> {
    let mut components = Vec::new();
    let name = match name.strip_prefix('/') {
        Some(name) => name,
        None => {
            let directory = from.rsplit_once('/').map_or("", |(directory, _)| directory);
            components.extend(
                directory
                    .split('/')
                    .filter(|component| !component.is_empty()),
            );
            name
        }
    };
    for component in name.split('/') {
        match component {
            "." => {}
            ".." => {
                components.pop();
            }
            component => components.push(component),
        }
    }
    let mut resolved = String::new();
    for component in components {
        resolved.push('/');
        resolved.push_str(component);
    }
    if resolved.is_empty() {
        resolved.push('/');
    }

    Ok(VfsPath::new(resolved)?)
}

fn merge(pieces: Vec<Chunk>) -> String {
    let mut merged = String::new();
    for piece in pieces {
        if !merged.is_empty() && !merged.ends_with('\n') {
            merged.push('\n');
        }
        writeln!(merged, "#line {} \"{}\"", piece.first_line, piece.path)
            .expect("writing into a string cannot fail");
        merged.push_str(&piece.text);
    }
    merged
}

/// The text of one shader, as the compiler reads it.
#[derive(Debug)]
pub struct ShaderContent {
    source: String,
}

impl Content for ShaderContent {}

impl ShaderContent {
    /// Creates content that carries `source`.
    ///
    /// The text must already carry its expanded includes, because the processor
    /// only compiles it. Anchors are optional: they only make a diagnostic name
    /// the file the author wrote.
    #[must_use]
    pub fn new(source: impl Into<String>) -> Self {
        Self {
            source: source.into(),
        }
    }

    pub(crate) fn source(&self) -> &str {
        &self.source
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use bytes::Bytes;
    use parking_lot::Mutex;
    use vfs::{DirEntry, MemorySource, Mount, MountPoint, RelPath, Source, Vfs, VfsPath};

    use crate::AssetImportError;
    use crate::content::{ContentImporter, Reads};

    use super::{ShaderContent, ShaderImporter};

    fn vfs() -> Vfs {
        let source = Arc::new(MemorySource::new());
        let mut builder = Vfs::builder("assets-pipeline-tests", "assets-pipeline").unwrap();
        builder.mount(Mount {
            point: MountPoint::new("/").unwrap(),
            sources: vec![source],
        });
        builder.build()
    }

    fn mounted(source: Arc<dyn Source>) -> Vfs {
        let mut builder = Vfs::builder("assets-pipeline-tests", "assets-pipeline").unwrap();
        builder.mount(Mount {
            point: MountPoint::new("/").unwrap(),
            sources: vec![source],
        });
        builder.build()
    }

    fn save(vfs: &Vfs, path: &str, data: &[u8]) -> VfsPath {
        let path = VfsPath::new(path).unwrap();
        vfs.save(&path, data).unwrap();
        path
    }

    fn import(files: &[(&str, &str)], root: &str) -> Result<ShaderContent, AssetImportError> {
        let vfs = vfs();
        for (path, text) in files {
            save(&vfs, path, text.as_bytes());
        }
        let root = VfsPath::new(root).unwrap();
        ShaderImporter::new(&vfs).import_recording(&root, &Reads::new())
    }

    #[test]
    fn shader_source_imports_through_the_vfs() {
        let vfs = vfs();
        let text = "[shader(\"fragment\")]\nfloat4 main() : SV_Target { return 0; }\n";
        let path = save(&vfs, "/shaders/main.slang", text.as_bytes());

        let content = ShaderImporter::new(&vfs)
            .import_recording(&path, &Reads::new())
            .unwrap();

        assert_eq!(
            content.source(),
            format!("#line 1 \"/shaders/main.slang\"\n{text}")
        );
    }

    #[test]
    fn one_byte_order_mark_is_removed() {
        let vfs = vfs();
        let path = save(
            &vfs,
            "/shaders/main.slang",
            "\u{feff}float4 main() : SV_Target { return 0; }\n".as_bytes(),
        );

        let content = ShaderImporter::new(&vfs)
            .import_recording(&path, &Reads::new())
            .unwrap();

        assert_eq!(
            content.source(),
            "#line 1 \"/shaders/main.slang\"\nfloat4 main() : SV_Target { return 0; }\n"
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

        let content = ShaderImporter::new(&vfs)
            .import_recording(&path, &Reads::new())
            .unwrap();

        assert_eq!(
            content.source(),
            "#line 1 \"/shaders/main.slang\"\n\u{feff}text"
        );
    }

    #[test]
    fn a_source_the_vfs_cannot_read_reports_the_read_error() {
        let vfs = vfs();
        let path = VfsPath::new("/shaders/missing.slang").unwrap();

        let error = ShaderImporter::new(&vfs)
            .import_recording(&path, &Reads::new())
            .unwrap_err();

        assert!(matches!(
            error,
            AssetImportError::Io(ref error) if error.kind() == std::io::ErrorKind::NotFound
        ));
    }

    #[test]
    fn source_that_is_not_utf8_reports_unreadable() {
        let vfs = vfs();
        let path = save(&vfs, "/shaders/main.slang", &[b'f', 0xff, 0xfe]);

        let error = ShaderImporter::new(&vfs)
            .import_recording(&path, &Reads::new())
            .unwrap_err();

        assert!(matches!(error, AssetImportError::Unreadable));
    }

    #[test]
    fn an_include_is_expanded_into_the_content() {
        let content = import(
            &[
                (
                    "/shaders/main.slang",
                    "#include \"common.slang\"\nfloat4 main() : SV_Target { return common(); }\n",
                ),
                ("/shaders/common.slang", "float common() { return 0; }\n"),
            ],
            "/shaders/main.slang",
        )
        .unwrap();

        assert!(content.source().contains("float common() { return 0; }\n"));
        assert!(!content.source().contains("#include"));
    }

    #[test]
    fn a_byte_order_mark_in_an_include_is_removed() {
        let content = import(
            &[
                ("/shaders/main.slang", "#include \"common.slang\"\n"),
                (
                    "/shaders/common.slang",
                    "\u{feff}float common() { return 0; }\n",
                ),
            ],
            "/shaders/main.slang",
        )
        .unwrap();

        assert_eq!(
            content.source(),
            "#line 1 \"/shaders/common.slang\"\nfloat common() { return 0; }\n"
        );
    }

    #[test]
    fn every_piece_is_preceded_by_an_anchor_naming_its_file_and_first_line() {
        let content = import(
            &[
                (
                    "/shaders/main.slang",
                    "// head\n#include \"common.slang\"\nfloat4 main() : SV_Target { return common(); }\n",
                ),
                ("/shaders/common.slang", "float common() { return 0; }\n"),
            ],
            "/shaders/main.slang",
        )
        .unwrap();

        assert_eq!(
            content.source(),
            "#line 1 \"/shaders/main.slang\"\n// head\n#line 1 \"/shaders/common.slang\"\nfloat common() { return 0; }\n#line 3 \"/shaders/main.slang\"\nfloat4 main() : SV_Target { return common(); }\n"
        );
    }

    #[test]
    fn a_piece_after_a_nested_include_keeps_its_authored_line() {
        let content = import(
            &[
                ("/shaders/main.slang", "#include \"lib/math.slang\"\n"),
                (
                    "/shaders/lib/math.slang",
                    "#include \"constants.slang\"\nfloat pi() { return constants_pi; }\n",
                ),
                (
                    "/shaders/lib/constants.slang",
                    "static const float constants_pi = 3.14;\n",
                ),
            ],
            "/shaders/main.slang",
        )
        .unwrap();

        assert_eq!(
            content.source(),
            "#line 1 \"/shaders/lib/constants.slang\"\nstatic const float constants_pi = 3.14;\n#line 2 \"/shaders/lib/math.slang\"\nfloat pi() { return constants_pi; }\n"
        );
    }

    #[test]
    fn a_nested_include_resolves_against_the_file_that_contains_it() {
        let content = import(
            &[
                ("/shaders/main.slang", "#include \"lib/math.slang\"\n"),
                (
                    "/shaders/lib/math.slang",
                    "#include \"constants.slang\"\nfloat pi() { return constants_pi; }\n",
                ),
                (
                    "/shaders/lib/constants.slang",
                    "static const float constants_pi = 3.14;\n",
                ),
            ],
            "/shaders/main.slang",
        )
        .unwrap();

        assert!(
            content
                .source()
                .contains("static const float constants_pi = 3.14;\n")
        );
        assert!(
            content
                .source()
                .contains("#line 1 \"/shaders/lib/constants.slang\"")
        );
    }

    #[test]
    fn a_parent_component_resolves_and_cannot_escape_the_root() {
        let content = import(
            &[
                (
                    "/shaders/main.slang",
                    "#include \"../shared/color.slang\"\n",
                ),
                (
                    "/shared/color.slang",
                    "#include \"../../../top.slang\"\nfloat4 color() { return 1; }\n",
                ),
                ("/top.slang", "float top() { return 0; }\n"),
            ],
            "/shaders/main.slang",
        )
        .unwrap();

        assert!(content.source().contains("float top() { return 0; }\n"));
        assert!(content.source().contains("#line 1 \"/top.slang\""));
        assert!(content.source().contains("float4 color() { return 1; }\n"));
    }

    #[test]
    fn an_include_that_starts_at_the_root_is_accepted() {
        let content = import(
            &[
                ("/shaders/main.slang", "#include \"/shared/color.slang\"\n"),
                ("/shared/color.slang", "float4 color() { return 1; }\n"),
            ],
            "/shaders/main.slang",
        )
        .unwrap();

        assert!(content.source().contains("float4 color() { return 1; }\n"));
        assert!(content.source().contains("#line 1 \"/shared/color.slang\""));
    }

    #[test]
    fn a_missing_include_reports_missing_data() {
        let error = import(
            &[("/shaders/main.slang", "#include \"absent.slang\"\n")],
            "/shaders/main.slang",
        )
        .unwrap_err();

        assert!(matches!(error, AssetImportError::MissingData));
    }

    #[test]
    fn an_include_that_names_a_directory_reports_missing_data() {
        let error = import(
            &[
                ("/shaders/main.slang", "#include \"lib\"\n"),
                (
                    "/shaders/lib/common.slang",
                    "float common() { return 0; }\n",
                ),
            ],
            "/shaders/main.slang",
        )
        .unwrap_err();

        assert!(matches!(error, AssetImportError::MissingData));
    }

    #[test]
    fn an_include_that_resolves_to_the_root_reports_missing_data() {
        let error = import(
            &[("/shaders/main.slang", "#include \"..\"\n")],
            "/shaders/main.slang",
        )
        .unwrap_err();

        assert!(matches!(error, AssetImportError::MissingData));
    }

    #[test]
    fn an_invalid_include_name_reports_a_path_error() {
        let error = import(
            &[("/shaders/main.slang", "#include \"Shared/color.slang\"\n")],
            "/shaders/main.slang",
        )
        .unwrap_err();

        assert!(matches!(error, AssetImportError::Path(_)));
    }

    #[test]
    fn a_recursive_include_reports_unreadable() {
        let error = import(
            &[("/shaders/main.slang", "#include \"main.slang\"\n")],
            "/shaders/main.slang",
        )
        .unwrap_err();

        assert!(matches!(error, AssetImportError::Unreadable));
    }

    #[test]
    fn a_malformed_directive_reports_unreadable() {
        for text in ["#include\n", "#include common.slang\n", "#include \"\"\n"] {
            let error =
                import(&[("/shaders/main.slang", text)], "/shaders/main.slang").unwrap_err();

            assert!(matches!(error, AssetImportError::Unreadable), "{text}");
        }
    }

    #[test]
    fn an_include_with_a_trailing_comment_expands() {
        for comment in ["// note", "/* note */"] {
            let main = format!(
                "#include \"common.slang\" {comment}\nfloat4 main() : SV_Target {{ return common(); }}\n"
            );
            let content = import(
                &[
                    ("/shaders/main.slang", main.as_str()),
                    ("/shaders/common.slang", "float common() { return 0; }\n"),
                ],
                "/shaders/main.slang",
            )
            .unwrap();

            assert!(
                content.source().contains("float common() { return 0; }\n"),
                "{comment}"
            );
            assert!(!content.source().contains("#include"), "{comment}");
        }
    }

    #[test]
    fn an_unclosed_block_comment_reports_unreadable() {
        let error = import(
            &[
                ("/shaders/main.slang", "#include \"a.slang\" /* note\n"),
                ("/shaders/a.slang", "float a() { return 0; }\n"),
            ],
            "/shaders/main.slang",
        )
        .unwrap_err();

        assert!(matches!(error, AssetImportError::Unreadable));
    }

    #[test]
    fn a_directive_after_a_comment_reports_unreadable() {
        let error = import(
            &[
                (
                    "/shaders/main.slang",
                    "#include \"a.slang\" /* note */ #include \"b.slang\"\n",
                ),
                ("/shaders/a.slang", "float a() { return 0; }\n"),
                ("/shaders/b.slang", "float b() { return 0; }\n"),
            ],
            "/shaders/main.slang",
        )
        .unwrap_err();

        assert!(matches!(error, AssetImportError::Unreadable));
    }

    #[test]
    fn two_directives_on_one_line_report_unreadable() {
        let error = import(
            &[
                (
                    "/shaders/main.slang",
                    "#include \"a.slang\" #include \"b.slang\"\n",
                ),
                ("/shaders/a.slang", "float a() { return 0; }\n"),
                ("/shaders/b.slang", "float b() { return 0; }\n"),
            ],
            "/shaders/main.slang",
        )
        .unwrap_err();

        assert!(matches!(error, AssetImportError::Unreadable));
    }

    #[test]
    fn a_piece_without_a_trailing_newline_is_separated() {
        let content = import(
            &[
                (
                    "/shaders/main.slang",
                    "#include \"common.slang\"\nfloat4 main() : SV_Target { return common(); }\n",
                ),
                ("/shaders/common.slang", "float common() { return 0; }"),
            ],
            "/shaders/main.slang",
        )
        .unwrap();

        assert_eq!(
            content.source(),
            "#line 1 \"/shaders/common.slang\"\nfloat common() { return 0; }\n#line 2 \"/shaders/main.slang\"\nfloat4 main() : SV_Target { return common(); }\n"
        );
    }

    #[test]
    fn a_crlf_source_keeps_its_lines() {
        let content = import(
            &[
                (
                    "/shaders/main.slang",
                    "#include \"common.slang\"\r\nfloat4 main() : SV_Target { return common(); }\r\n",
                ),
                (
                    "/shaders/common.slang",
                    "float common() { return 0; }\r\n",
                ),
            ],
            "/shaders/main.slang",
        )
        .unwrap();

        assert_eq!(
            content.source(),
            "#line 1 \"/shaders/common.slang\"\nfloat common() { return 0; }\r\n#line 2 \"/shaders/main.slang\"\nfloat4 main() : SV_Target { return common(); }\r\n"
        );
    }

    #[test]
    fn an_include_that_is_not_utf8_reports_unreadable() {
        let vfs = vfs();
        save(&vfs, "/shaders/main.slang", b"#include \"common.slang\"\n");
        save(&vfs, "/shaders/common.slang", &[b'f', 0xff, 0xfe]);
        let path = VfsPath::new("/shaders/main.slang").unwrap();

        let error = ShaderImporter::new(&vfs)
            .import_recording(&path, &Reads::new())
            .unwrap_err();

        assert!(matches!(error, AssetImportError::Unreadable));
    }

    #[test]
    fn an_include_beside_the_root_file_resolves() {
        let content = import(
            &[
                (
                    "/main.slang",
                    "#include \"common.slang\"\nfloat4 main() : SV_Target { return common(); }\n",
                ),
                ("/common.slang", "float common() { return 0; }\n"),
            ],
            "/main.slang",
        )
        .unwrap();

        assert!(content.source().contains("float common() { return 0; }\n"));
        assert!(content.source().contains("#line 1 \"/common.slang\""));
    }

    #[test]
    fn a_self_include_through_a_parent_component_reports_unreadable() {
        let error = import(
            &[("/a/b.slang", "#include \"../a/b.slang\"\n")],
            "/a/b.slang",
        )
        .unwrap_err();

        assert!(matches!(error, AssetImportError::Unreadable));
    }

    #[test]
    fn import_is_deterministic() {
        let files = [
            (
                "/shaders/main.slang",
                "#include \"a.slang\"\n#include \"b.slang\"\n",
            ),
            (
                "/shaders/a.slang",
                "#include \"shared.slang\"\nfloat a() { return 0; }\n",
            ),
            (
                "/shaders/b.slang",
                "#include \"shared.slang\"\nfloat b() { return 0; }\n",
            ),
            ("/shaders/shared.slang", "float shared() { return 0; }\n"),
        ];

        let first = import(&files, "/shaders/main.slang").unwrap();
        let second = import(&files, "/shaders/main.slang").unwrap();

        assert_eq!(first.source(), second.source());
    }

    #[test]
    fn a_deep_include_chain_expands() {
        let mut chain = Vec::new();
        for index in 0..200 {
            let text = if index == 199 {
                "float leaf() { return 0; }\n".to_owned()
            } else {
                format!("#include \"{}.slang\"\n", index + 1)
            };
            chain.push((format!("/shaders/{index}.slang"), text));
        }
        let files: Vec<(&str, &str)> = chain
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_str()))
            .collect();

        let content = import(&files, "/shaders/0.slang").unwrap();

        assert_eq!(
            content
                .source()
                .matches("float leaf() { return 0; }")
                .count(),
            1
        );
    }

    struct CountingSource {
        inner: MemorySource,
        reads: Mutex<BTreeMap<String, usize>>,
    }

    impl CountingSource {
        fn new(files: &[(&str, &str)]) -> Arc<Self> {
            let inner = MemorySource::new();
            for (path, text) in files {
                inner.insert(*path, text.to_string()).unwrap();
            }
            Arc::new(Self {
                inner,
                reads: Mutex::new(BTreeMap::new()),
            })
        }

        fn reads(&self) -> BTreeMap<String, usize> {
            self.reads.lock().clone()
        }
    }

    impl Source for CountingSource {
        fn read(&self, path: &RelPath<'_>) -> std::io::Result<Bytes> {
            *self
                .reads
                .lock()
                .entry(path.as_str().to_owned())
                .or_insert(0) += 1;
            self.inner.read(path)
        }

        fn read_dir(&self, path: &RelPath<'_>) -> std::io::Result<Vec<DirEntry>> {
            self.inner.read_dir(path)
        }
    }

    #[test]
    fn each_file_is_read_once_per_import() {
        let source = CountingSource::new(&[
            (
                "shaders/main.slang",
                "#include \"a.slang\"\n#include \"b.slang\"\n",
            ),
            (
                "shaders/a.slang",
                "#include \"shared.slang\"\nfloat a() { return 0; }\n",
            ),
            (
                "shaders/b.slang",
                "#include \"shared.slang\"\nfloat b() { return 0; }\n",
            ),
            ("shaders/shared.slang", "float shared() { return 0; }\n"),
        ]);
        let vfs = mounted(source.clone());
        let path = VfsPath::new("/shaders/main.slang").unwrap();

        ShaderImporter::new(&vfs)
            .import_recording(&path, &Reads::new())
            .unwrap();

        assert_eq!(
            source.reads(),
            BTreeMap::from([
                ("shaders/a.slang".to_owned(), 1),
                ("shaders/b.slang".to_owned(), 1),
                ("shaders/main.slang".to_owned(), 1),
                ("shaders/shared.slang".to_owned(), 1),
            ])
        );
    }
}
