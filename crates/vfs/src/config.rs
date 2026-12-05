//! Optional TOML configuration.

use std::{
    fs,
    path::{Path, PathBuf},
};

use directories::ProjectDirs;
use serde::Deserialize;

use crate::{error::VfsError, mount::Mount};

/// A VFS configuration.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VfsConfig {
    #[serde(rename = "mount", default)]
    mounts: Vec<MountConfig>,
}

/// One mount in a configuration.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MountConfig {
    /// The mount point.
    pub point: String,
    /// The mount priority.
    #[serde(default)]
    pub priority: u8,
    /// Whether writes are allowed.
    #[serde(default)]
    pub writable: bool,
    /// The source.
    pub source: SourceConfig,
}

/// A source in a configuration.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum SourceConfig {
    /// A pack file.
    Pack {
        /// The pack path.
        pack: PathBuf,
    },
    /// A physical directory.
    Dir {
        /// The directory path.
        dir: PathBuf,
    },
    /// A user data directory.
    UserData {
        /// The subdirectory under the project data directory.
        user_data: String,
    },
    /// The project configuration directory.
    ConfigDir {
        /// Must be true.
        config_dir: bool,
    },
    /// The project cache directory.
    CacheDir {
        /// Must be true.
        cache_dir: bool,
    },
}

impl VfsConfig {
    /// Loads and resolves a configuration file.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, VfsError> {
        let path = path.as_ref();
        let text = fs::read_to_string(path)?;
        let base = path.parent().unwrap_or_else(|| Path::new("."));
        Self::from_toml_str(&text, base)
    }

    /// Parses and resolves a configuration from TOML.
    pub fn from_toml_str(text: &str, base: &Path) -> Result<Self, VfsError> {
        let mut config: Self =
            toml::from_str(text).map_err(|error| VfsError::Config(error.to_string()))?;
        config.resolve(base)?;
        Ok(config)
    }

    /// Returns the configured mounts.
    pub fn mounts(&self) -> Result<Vec<Mount>, VfsError> {
        self.mounts.iter().map(MountConfig::mount).collect()
    }

    fn resolve(&mut self, base: &Path) -> Result<(), VfsError> {
        for mount in &mut self.mounts {
            mount.source = match &mount.source {
                SourceConfig::Pack { pack } => SourceConfig::Pack {
                    pack: resolve_path(base, pack),
                },
                SourceConfig::Dir { dir } => SourceConfig::Dir {
                    dir: resolve_path(base, dir),
                },
                // No test covers the three project directory sources. They create
                // directories in the real user profile.
                SourceConfig::UserData { user_data } => {
                    let dir = project_dirs()?.data_dir().join(user_data);
                    create_dir(&dir)?;
                    SourceConfig::Dir { dir }
                }
                SourceConfig::ConfigDir { config_dir } => {
                    if !config_dir {
                        return Err(VfsError::Config("config_dir must be true".into()));
                    }
                    let dir = project_dirs()?.config_dir().to_owned();
                    create_dir(&dir)?;
                    SourceConfig::Dir { dir }
                }
                SourceConfig::CacheDir { cache_dir } => {
                    if !cache_dir {
                        return Err(VfsError::Config("cache_dir must be true".into()));
                    }
                    let dir = project_dirs()?.cache_dir().to_owned();
                    create_dir(&dir)?;
                    SourceConfig::Dir { dir }
                }
            };
        }

        Ok(())
    }
}

impl MountConfig {
    fn mount(&self) -> Result<Mount, VfsError> {
        // Tests run in debug builds, so no test reaches this guard.
        if cfg!(not(debug_assertions)) && self.point == "/res" && self.writable {
            return Err(VfsError::Config(
                "/res is read-only in release builds".into(),
            ));
        }

        match &self.source {
            SourceConfig::Pack { pack } => {
                if self.writable {
                    return Err(VfsError::Config(format!(
                        "mount {} is writable but a pack is read-only",
                        self.point
                    )));
                }
                Mount::pack(&self.point, pack, self.priority)
            }
            SourceConfig::Dir { dir } => Mount::dir(&self.point, dir, self.priority)
                .map(|mount| mount.writable(self.writable)),
            SourceConfig::UserData { .. }
            | SourceConfig::ConfigDir { .. }
            | SourceConfig::CacheDir { .. } => Err(VfsError::Config(
                "unresolved project directory source".into(),
            )),
        }
    }
}

fn resolve_path(base: &Path, path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_owned()
    } else {
        base.join(path)
    }
}

fn project_dirs() -> Result<ProjectDirs, VfsError> {
    ProjectDirs::from("", "", "dcrawl")
        .ok_or_else(|| VfsError::Config("cannot determine project directories".into()))
}

fn create_dir(path: &Path) -> Result<(), VfsError> {
    fs::create_dir_all(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_relative_sources() {
        let dir = tempfile::tempdir().unwrap();
        let config = VfsConfig::from_toml_str(
            r#"
[[mount]]
point = "/res"
priority = 0
source = { pack = "game.pak" }

[[mount]]
point = "/dev"
priority = 1
source = { dir = "assets" }
"#,
            dir.path(),
        )
        .unwrap();

        let mounts = &config.mounts;
        assert_eq!(mounts.len(), 2);
        assert_eq!(mounts[0].point, "/res");
        assert!(matches!(
            &mounts[0].source,
            SourceConfig::Pack { pack } if pack == &dir.path().join("game.pak")
        ));
        assert_eq!(mounts[1].point, "/dev");
        assert!(matches!(
            &mounts[1].source,
            SourceConfig::Dir { dir: path } if path == &dir.path().join("assets")
        ));
    }

    #[test]
    fn rejects_unknown_keys() {
        let dir = tempfile::tempdir().unwrap();
        let error = VfsConfig::from_toml_str(
            r#"
[[mount]]
point = "/res"
source = { dir = "assets" }
unknown = true
"#,
            dir.path(),
        )
        .unwrap_err();
        assert!(matches!(error, VfsError::Config(_)));
    }

    #[test]
    fn rejects_writable_pack() {
        let dir = tempfile::tempdir().unwrap();
        let config = VfsConfig::from_toml_str(
            r#"
[[mount]]
point = "/res"
writable = true
source = { pack = "game.pak" }
"#,
            dir.path(),
        )
        .unwrap();
        assert!(matches!(config.mounts(), Err(VfsError::Config(_))));
    }

    #[test]
    fn loads_a_file_and_resolves_paths_against_its_directory() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vfs.toml");
        let absolute = std::env::temp_dir().join("dcrawl-absolute-assets");
        let text = format!(
            r#"
[[mount]]
point = "/res"
source = {{ pack = "game.pak" }}

[[mount]]
point = "/abs"
source = {{ dir = {absolute:?} }}
"#,
            absolute = absolute.to_string_lossy()
        );
        fs::write(&path, text).unwrap();

        let config = VfsConfig::load(&path).unwrap();
        assert!(matches!(
            &config.mounts[0].source,
            SourceConfig::Pack { pack } if pack == &dir.path().join("game.pak")
        ));
        assert!(matches!(
            &config.mounts[1].source,
            SourceConfig::Dir { dir } if dir == &absolute
        ));
    }

    #[test]
    fn rejects_invalid_toml_and_missing_files() {
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(
            VfsConfig::from_toml_str("not toml", dir.path()),
            Err(VfsError::Config(_))
        ));
        assert!(matches!(
            VfsConfig::load(dir.path().join("missing.toml")),
            Err(VfsError::Io(_))
        ));
    }

    #[test]
    fn rejects_false_project_directory_sources() {
        let dir = tempfile::tempdir().unwrap();
        for source in [
            "source = { config_dir = false }",
            "source = { cache_dir = false }",
        ] {
            let text = format!("[[mount]]\npoint = \"/x\"\n{source}\n");
            assert!(matches!(
                VfsConfig::from_toml_str(&text, dir.path()),
                Err(VfsError::Config(_))
            ));
        }
    }

    #[test]
    fn mounts_resolve_to_usable_sources() {
        let dir = tempfile::tempdir().unwrap();
        let assets = dir.path().join("assets");
        fs::create_dir(&assets).unwrap();
        fs::write(assets.join("a.txt"), b"a").unwrap();
        let config = VfsConfig::from_toml_str(
            r#"
[[mount]]
point = "/dev"
writable = true
source = { dir = "assets" }
"#,
            dir.path(),
        )
        .unwrap();

        let mounts = config.mounts().unwrap();
        assert_eq!(mounts.len(), 1);
        assert_eq!(mounts[0].point.as_str(), "/dev");
        assert!(mounts[0].writable);
        let metadata = mounts[0]
            .source
            .metadata(&crate::path::RelPath::new("a.txt").unwrap())
            .unwrap();
        assert!(metadata.is_file());
    }

    #[test]
    fn defaults_are_priority_zero_and_not_writable() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("assets")).unwrap();
        let config = VfsConfig::from_toml_str(
            "[[mount]]\npoint = \"/dev\"\nsource = { dir = \"assets\" }\n",
            dir.path(),
        )
        .unwrap();

        let mounts = config.mounts().unwrap();
        assert_eq!(mounts.len(), 1);
        assert_eq!(mounts[0].priority, 0);
        assert!(!mounts[0].writable);
    }
}
