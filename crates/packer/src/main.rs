//! The DCPK packer command-line tool.

use std::{
    collections::BTreeSet,
    fs::{self, File},
    path::{Path, PathBuf},
    process::ExitCode,
};

use clap::{Parser, Subcommand};
use globset::GlobMatcher;
use serde::Deserialize;
use vfs::{Compression, PackOptions, PackWriter, PackageSource, RelPath, Source};

#[derive(Debug, Parser)]
#[command(name = "packer", version, about = "Build and inspect DCPK packs")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Build a pack from a directory.
    Build {
        /// The manifest path.
        #[arg(long)]
        manifest: PathBuf,
        /// The output pack path.
        #[arg(long)]
        out: PathBuf,
        /// The asset root. Defaults to the manifest directory.
        #[arg(long)]
        root: Option<PathBuf>,
        /// Worker count. Accepted for compatibility.
        #[arg(long, default_value_t = 1)]
        jobs: usize,
        /// Verify the pack after writing it.
        #[arg(long)]
        verify: bool,
    },
    /// Print pack metadata.
    List {
        /// The pack path.
        pack: PathBuf,
    },
    /// Validate a pack.
    Verify {
        /// The pack path.
        pack: PathBuf,
        /// Read and hash every entry.
        #[arg(long)]
        full: bool,
    },
    /// Extract every entry.
    Extract {
        /// The pack path.
        pack: PathBuf,
        /// The output directory.
        #[arg(long)]
        out: PathBuf,
    },
    /// Compare two packs. Not implemented yet.
    Diff {
        /// The old pack.
        old: PathBuf,
        /// The new pack.
        new: PathBuf,
        /// The output patch path.
        #[arg(long)]
        out: PathBuf,
    },
}

#[derive(Debug, Deserialize)]
struct Manifest {
    pack: PackSection,
    #[serde(default)]
    compression: CompressionSection,
}

#[derive(Debug, Deserialize)]
struct PackSection {
    name: String,
    version: u32,
    #[serde(default = "default_chunk_size")]
    chunk_size: u32,
    #[serde(default = "default_alignment")]
    alignment: u32,
}

#[derive(Debug, Deserialize)]
struct CompressionSection {
    #[serde(default)]
    default: MethodName,
    #[serde(default = "default_level")]
    level: i32,
    #[serde(default, rename = "rule")]
    rules: Vec<Rule>,
}

impl Default for CompressionSection {
    fn default() -> Self {
        Self {
            default: MethodName::Zstd,
            level: default_level(),
            rules: Vec::new(),
        }
    }
}

#[derive(Debug, Deserialize)]
struct Rule {
    glob: String,
    method: MethodName,
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum MethodName {
    Stored,
    #[default]
    Zstd,
}

impl From<MethodName> for Compression {
    fn from(method: MethodName) -> Self {
        match method {
            MethodName::Stored => Self::Stored,
            MethodName::Zstd => Self::Zstd,
        }
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("packer: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    match Cli::parse().command {
        Command::Build {
            manifest,
            out,
            root,
            jobs: _,
            verify,
        } => build(&manifest, &out, root.as_deref(), verify),
        Command::List { pack } => {
            let source = PackageSource::open(pack)?;
            let metadata = source.pack_metadata();
            println!("format_version {}", metadata.format_version);
            println!("pack_version {}", metadata.pack_version);
            println!("entry_count {}", metadata.entry_count);
            println!("chunk_count {}", metadata.chunk_count);
            Ok(())
        }
        Command::Verify { pack, full } => {
            let source = PackageSource::open(pack)?;
            source.verify(full)?;
            println!("ok");
            Ok(())
        }
        Command::Extract { pack, out } => extract(&pack, &out),
        Command::Diff { old, new, out } => {
            let _ = (old, new, out);
            Err("packer diff is not implemented yet".into())
        }
    }
}

fn build(
    manifest_path: &Path,
    out: &Path,
    root: Option<&Path>,
    verify: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let manifest_path = fs::canonicalize(manifest_path)?;
    let text = fs::read_to_string(&manifest_path)?;
    let manifest: Manifest = toml::from_str(&text)?;
    if manifest.pack.version == 0 {
        return Err("pack version must be at least 1".into());
    }

    if manifest.pack.chunk_size < 32 * 1024 {
        return Err("chunk_size must be at least 32768".into());
    }

    if manifest.pack.alignment == 0 || !manifest.pack.alignment.is_power_of_two() {
        return Err("alignment must be a nonzero power of two".into());
    }

    let root = root
        .map(Path::to_owned)
        .or_else(|| {
            manifest_path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .map(Path::to_owned)
        })
        .unwrap_or_else(|| PathBuf::from("."));
    let root = fs::canonicalize(root)?;
    let files = collect_files(&root)?;
    let rules = build_rules(&manifest.compression.rules)?;

    let out = if out.is_absolute() {
        out.to_owned()
    } else {
        std::env::current_dir()?.join(out)
    };
    let out_parent = out.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(out_parent)?;
    let out =
        fs::canonicalize(out_parent)?.join(out.file_name().ok_or("output path has no file name")?);

    let temporary = temporary_path(&out);
    let files = files
        .into_iter()
        .filter(|path| path != &manifest_path && path != &out && path != &temporary)
        .collect::<Vec<_>>();
    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        let file = File::create(&temporary)?;
        let options = PackOptions {
            chunk_size: manifest.pack.chunk_size,
            alignment: manifest.pack.alignment,
            zstd_level: manifest.compression.level,
            content_hash: true,
        };
        let mut writer = PackWriter::new(file, manifest.pack.version, options)?;

        for path in files {
            let relative = path
                .strip_prefix(&root)?
                .to_string_lossy()
                .replace('\\', "/");
            RelPath::new(&relative)?;
            let metadata = fs::metadata(root.join(&relative))?;
            let compression = choose_method(
                &relative,
                metadata.len(),
                manifest.pack.alignment,
                manifest.compression.default,
                &rules,
            );
            let file = File::open(root.join(&relative))?;
            writer.add_file(&relative, metadata.len(), file, compression)?;
        }

        let file = writer.finish()?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, &out)?;
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result?;

    if verify {
        let source = PackageSource::open(&out)?;
        source.verify(true)?;
    }

    println!(
        "built {} ({} v{})",
        out.display(),
        manifest.pack.name,
        manifest.pack.version
    );
    Ok(())
}

fn extract(pack: &Path, out: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let source = PackageSource::open(pack)?;
    for path in source.entry_paths() {
        let target = out.join(path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let data = source.read(&RelPath::new(path)?)?;
        fs::write(target, data)?;
    }
    println!("extracted {}", out.display());
    Ok(())
}

fn collect_files(root: &Path) -> Result<Vec<PathBuf>, Box<dyn std::error::Error>> {
    let mut files = BTreeSet::new();
    collect_dir(root, &mut files)?;
    Ok(files.into_iter().collect())
}

fn collect_dir(
    dir: &Path,
    files: &mut BTreeSet<PathBuf>,
) -> Result<(), Box<dyn std::error::Error>> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            return Err(format!("symbolic link is not allowed: {}", entry.path().display()).into());
        }
        if file_type.is_dir() {
            collect_dir(&entry.path(), files)?;
        } else if file_type.is_file() {
            files.insert(entry.path());
        }
    }
    Ok(())
}

fn build_rules(
    rules: &[Rule],
) -> Result<Vec<(GlobMatcher, MethodName)>, Box<dyn std::error::Error>> {
    let mut matchers = Vec::with_capacity(rules.len());
    for rule in rules {
        matchers.push((
            globset::Glob::new(&rule.glob)?.compile_matcher(),
            rule.method,
        ));
    }
    Ok(matchers)
}

fn choose_method(
    path: &str,
    len: u64,
    alignment: u32,
    default: MethodName,
    rules: &[(GlobMatcher, MethodName)],
) -> Compression {
    if len <= alignment as u64 {
        return Compression::Stored;
    }

    for (matcher, method) in rules {
        if matcher.is_match(path) {
            return (*method).into();
        }
    }

    default.into()
}

fn temporary_path(out: &Path) -> PathBuf {
    let name = out
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("pack");
    out.with_file_name(format!(".{name}.{}.tmp", std::process::id()))
}

const fn default_chunk_size() -> u32 {
    256 * 1024
}

const fn default_alignment() -> u32 {
    4096
}

const fn default_level() -> i32 {
    3
}
