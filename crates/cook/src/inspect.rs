// SPDX-License-Identifier: GPL-3.0-or-later

//! The `inspect` command: the Member Tree of a Bundle, the flat table of its
//! Members, or one Member of it.

use std::{
    collections::{BTreeMap, BTreeSet},
    process::ExitCode,
};

use assets::file::{DecodeError, Storage};
use assets::{
    Asset, AssetId, AssetName, AssetRef, AudioAsset, Bundle, BundleMember, ImageAsset, ModelAsset,
    ModelCollectionAsset, ShaderAsset,
};
use assets_pipeline::bundle::BundleConfig;
use assets_pipeline::processor::ProcessorRegistry;
use uuid::Uuid;
use vfs::VfsPath;

use crate::project::{Artifact, Project};
use crate::{ToolError, table, view};

/// The Bundle Form that the command reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Forms {
    /// The Debug Bundle when it lies there, and the Bundle file otherwise.
    Default,
    /// The Bundle file alone.
    File,
    /// The Debug Bundle alone.
    Debug,
    /// Both forms, with every Member that they do not agree on marked.
    Both,
}

/// The view of a Bundle that the command prints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// The Member Tree.
    Tree,
    /// The flat member table.
    Table,
}

/// What the `inspect` command prints.
#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
    /// The Bundle Name, or `None` when `asset` names the Member and the command
    /// reads every Bundle of the Output Tree.
    pub name: Option<&'a str>,
    /// The Member to report, by name or by Asset Id.
    pub asset: Option<&'a str>,
    /// The Bundle Form to read.
    pub forms: Forms,
    /// Whether a Member that two parents reach prints once.
    pub dedup: bool,
    /// The view of the Bundle.
    pub view: View,
}

/// The Bundle that the command read, and the artifact and the path that it read
/// it from.
struct Read {
    /// The Bundle that the reader gave.
    bundle: Bundle,
    /// The artifact that the command read.
    artifact: Artifact,
    /// The path that the command read.
    path: VfsPath,
}

/// Prints what `request` asks for, and gives the exit code of the run.
///
/// # Errors
///
/// Returns a [ToolError] when a Bundle Name or an Asset Id answers nothing, when
/// a Bundle does not open, or when a path does not hold.
pub fn run(project: &Project, request: &Request<'_>) -> Result<ExitCode, ToolError> {
    match request.asset {
        Some(asset) => member(project, request, asset),
        None => {
            let name = request
                .name
                .expect("the command line requires a name when no asset is named");
            let (_, path) = project.bundle(name)?;
            let text = whole(project, request, &path)?;
            print!("{text}");
            Ok(ExitCode::SUCCESS)
        }
    }
}

/// Prints the report of one Bundle, or of both of its forms.
///
/// # Errors
///
/// Returns a [ToolError] when the form that the caller asks for does not lie
/// there, when a Bundle does not open, or when a path does not hold.
fn whole(project: &Project, request: &Request<'_>, path: &VfsPath) -> Result<String, ToolError> {
    if request.forms == Forms::Both {
        return comparison(project, path);
    }

    let read = open(project, path, request.forms)?;
    let members = read.bundle.members();
    let mut text = header(&read.bundle, read.artifact, &read.path);
    text.push_str("\n\n");
    match request.view {
        View::Table => push(&mut text, table::lines(&members)),
        View::Tree => push(&mut text, tree(&read.bundle, &members, request.dedup)),
    }
    Ok(text)
}

/// Prints the two forms of the Bundle at `path` side by side, marking every
/// Member whose stored bytes differ between them.
///
/// # Errors
///
/// Returns a [ToolError] when a form does not lie there, when a Bundle does not
/// open, or when a path does not hold.
fn comparison(project: &Project, path: &VfsPath) -> Result<String, ToolError> {
    for artifact in [Artifact::File, Artifact::Debug] {
        if !artifact.holds(project, path) {
            return Err(ToolError::NoArtifact {
                path: path.clone(),
                artifact,
            });
        }
    }

    let file_at = Artifact::File.path(path)?;
    let debug_at = Artifact::Debug.path(path)?;
    let file = Bundle::open(project.vfs(), &file_at)?;
    let debug = Bundle::open(project.vfs(), &debug_at)?;
    let mut text = header(&file, Artifact::File, &file_at);
    text.push_str("\n\n");
    text.push_str(&header(&debug, Artifact::Debug, &debug_at));
    text.push_str("\n\n");

    let mut rows: BTreeMap<AssetId, (Option<BundleMember>, Option<BundleMember>)> = BTreeMap::new();
    for member in file.members() {
        let id = member.id();
        rows.entry(id).or_default().0 = Some(member);
    }
    for member in debug.members() {
        let id = member.id();
        rows.entry(id).or_default().1 = Some(member);
    }

    let mut lines = Vec::with_capacity(rows.len());
    for (id, (one, other)) in rows {
        let (member, mark) = match (one, other) {
            (Some(one), Some(_)) => {
                let mark = match (file.payload_hash(id), debug.payload_hash(id)) {
                    (Some(one), Some(other)) if one == other => "same",
                    (Some(_), Some(_)) => "differs",
                    _ => "unreadable",
                };
                (one, mark)
            }
            (Some(one), None) => (one, "only in the Bundle file"),
            (None, Some(other)) => (other, "only in the Debug Bundle"),
            (None, None) => continue,
        };
        lines.push(format!("{}  {mark}", label(&member)));
    }
    push(&mut text, lines);
    Ok(text)
}

/// Prints one Member of the Bundle that `request` reaches, with its payload
/// fields, its Processor Settings, the Members that it references and the
/// Members that reference it.
///
/// # Errors
///
/// Returns a [ToolError] when the Member answers nothing, when a Bundle does not
/// open, or when a path does not hold.
fn member(project: &Project, request: &Request<'_>, asset: &str) -> Result<ExitCode, ToolError> {
    let id = AssetId::from_hex(asset);
    let read = match request.name {
        Some(name) => {
            let (_, path) = project.bundle(name)?;
            open(project, &path, request.forms)?
        }
        None => search(project, request, asset, id)?,
    };

    let members = read.bundle.members();
    let target = find(&read.bundle, asset, id).ok_or_else(|| ToolError::UnknownMember {
        path: read.path.clone(),
        name: AssetName::new(asset),
    })?;
    let member = members
        .iter()
        .find(|member| member.id() == target)
        .ok_or_else(|| ToolError::UnknownMember {
            path: read.path.clone(),
            name: AssetName::new(asset),
        })?;

    let mut text = header(&read.bundle, read.artifact, &read.path);
    text.push_str("\n\n");
    text.push_str(&detail(project, &read.bundle, member, &members)?);
    print!("{text}");
    Ok(ExitCode::SUCCESS)
}

/// Returns the Member that `asset` names in `bundle`, or `None` when the form
/// holds none.
fn find(bundle: &Bundle, asset: &str, id: Option<AssetId>) -> Option<AssetId> {
    match id {
        Some(id) => bundle
            .members()
            .iter()
            .any(|member| member.id() == id)
            .then_some(id),
        None => bundle.get(asset).map(|reference| reference.id()),
    }
}

/// Returns the one Bundle of the Output Tree that holds the Member that `asset`
/// names, and the form of that Bundle that holds it.
///
/// An Asset Id names one Member of the project, so the search stops at the first
/// Bundle that holds it. A name reaches one Member of a Bundle, so a name that
/// two Bundles hold is refused rather than answered with either of them.
///
/// # Errors
///
/// Returns a [ToolError] when no Bundle of the Output Tree holds the Member, and
/// when two of them hold one of that name.
fn search(
    project: &Project,
    request: &Request<'_>,
    asset: &str,
    id: Option<AssetId>,
) -> Result<Read, ToolError> {
    let mut hits = Vec::new();
    for path in project.bundles()? {
        let Ok(read) = open(project, &path, request.forms) else {
            continue;
        };
        if find(&read.bundle, asset, id).is_some() {
            hits.push(read);
            if id.is_some() {
                break;
            }
        }
    }

    let mut hits = hits.into_iter();
    let Some(first) = hits.next() else {
        return Err(match id {
            Some(id) => ToolError::NoId { id },
            None => ToolError::NoMember {
                name: AssetName::new(asset),
            },
        });
    };
    if id.is_none()
        && let Some(second) = hits.next()
    {
        return Err(ToolError::NotUnique {
            name: AssetName::new(asset),
            first: first.path,
            second: second.path,
        });
    }
    Ok(first)
}

/// Returns the artifact of the Bundle at `path` that `forms` asks for.
///
/// # Errors
///
/// Returns a [ToolError] when the artifact that the caller asks for does not lie
/// in the Output Tree.
fn artifact(project: &Project, path: &VfsPath, forms: Forms) -> Result<Artifact, ToolError> {
    let forced = match forms {
        Forms::File => Some(Artifact::File),
        Forms::Debug => Some(Artifact::Debug),
        Forms::Both | Forms::Default => None,
    };
    if let Some(artifact) = forced {
        return match artifact.holds(project, path) {
            true => Ok(artifact),
            false => Err(ToolError::NoArtifact {
                path: path.clone(),
                artifact,
            }),
        };
    }
    if project.holds_debug(path) {
        return Ok(Artifact::Debug);
    }
    if project.holds_file(path) {
        return Ok(Artifact::File);
    }
    Err(ToolError::Missing { path: path.clone() })
}

/// Returns the Bundle that the command reads for the Bundle at `path`, with the
/// artifact and the path that it read.
///
/// # Errors
///
/// Returns a [ToolError] when the artifact that the caller asks for does not lie
/// in the Output Tree, or when the Bundle does not open.
fn open(project: &Project, path: &VfsPath, forms: Forms) -> Result<Read, ToolError> {
    let artifact = artifact(project, path, forms)?;
    let read = artifact.path(path)?;
    Ok(Read {
        bundle: Bundle::open(project.vfs(), &read)?,
        artifact,
        path: read,
    })
}

/// Returns the header of a report: the artifact that the command read, the path
/// that it read, the member count and the byte totals.
fn header(bundle: &Bundle, artifact: Artifact, path: &VfsPath) -> String {
    let members = bundle.members();
    let stored: u64 = members
        .iter()
        .map(|member| member.storage().stored_size())
        .sum();
    let uncompressed: u64 = members
        .iter()
        .map(|member| member.storage().uncompressed_size())
        .sum();
    format!(
        "{}  {path}  members {}  stored {stored}  uncompressed {uncompressed}",
        artifact.name(),
        members.len()
    )
}

/// Returns the Member Tree of `bundle`: every Root Asset above the Members that
/// its payload references, each edge labelled with the slot that reached it.
///
/// A Member that two parents reach prints below both of them, and `dedup` prints
/// it once below the first parent that reaches it. A Member that no parent
/// reaches prints at the top, so the tree hides no Member.
fn tree(bundle: &Bundle, members: &[BundleMember], dedup: bool) -> Vec<String> {
    let rows: BTreeMap<AssetId, &BundleMember> =
        members.iter().map(|member| (member.id(), member)).collect();
    let mut tree = Tree {
        bundle,
        rows,
        dedup,
        printed: BTreeSet::new(),
        visited: BTreeSet::new(),
        lines: Vec::new(),
    };

    let mut branch = BTreeSet::new();
    for member in members.iter().filter(|member| member.name().is_some()) {
        tree.node(member.id(), None, 0, &mut branch);
    }
    for member in members {
        if !tree.visited.contains(&member.id()) {
            tree.lines.push(row(member, None, 0));
        }
    }
    tree.lines
}

/// The Member Tree of one Bundle, as the walk builds it.
struct Tree<'a> {
    /// The Bundle whose payloads the walk decodes.
    bundle: &'a Bundle,
    /// The row of every Member, by Asset Id.
    rows: BTreeMap<AssetId, &'a BundleMember>,
    /// Whether a Member that two parents reach prints once.
    dedup: bool,
    /// The Members that the walk already printed.
    printed: BTreeSet<AssetId>,
    /// The Members that the walk reached.
    visited: BTreeSet<AssetId>,
    /// The lines that the walk printed, in the order of the tree.
    lines: Vec<String>,
}

impl Tree<'_> {
    /// Prints the Member `id` at `depth` below the slot `slot`, and then the
    /// Members that its payload references.
    fn node(
        &mut self,
        id: AssetId,
        slot: Option<&str>,
        depth: usize,
        branch: &mut BTreeSet<AssetId>,
    ) {
        self.visited.insert(id);
        let Some(member) = self.rows.get(&id).copied() else {
            let mut text = "  ".repeat(depth);
            if let Some(slot) = slot {
                text.push_str(slot);
                text.push_str(": ");
            }
            text.push_str(&format!("{id}  no Member holds this Asset Id"));
            self.lines.push(text);
            return;
        };
        if self.dedup && !self.printed.insert(id) {
            return;
        }

        let mut text = row(member, slot, depth);
        if branch.contains(&id) {
            text.push_str("  (the payload reaches this Member again)");
            self.lines.push(text);
            return;
        }
        match edges(self.bundle, member) {
            Err(error) => {
                text.push_str(&format!("  the payload does not decode: {error}"));
                self.lines.push(text);
            }
            Ok(edges) => {
                self.lines.push(text);
                branch.insert(id);
                for edge in edges {
                    self.node(edge.target, Some(&edge.slot), depth + 1, branch);
                }
                branch.remove(&id);
            }
        }
    }
}

/// One Member that a payload references, and the slot that reaches it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Edge {
    /// The slot that reached the Member: the name of a Model in a Model
    /// Collection Asset, or the material and the texture slot of a Model.
    slot: String,
    /// The Asset Id of the Member that the slot reaches.
    target: AssetId,
}

/// Returns the Members that the payload of `member` references, each with the
/// slot that reaches it.
///
/// Two payloads hold an Asset Ref and no other one does: a Model Collection
/// Asset names its Models, and a Model Asset names the Images of the texture
/// slots of its materials. Every other asset type references nothing, so the
/// whole graph of a Bundle follows from these two.
///
/// # Errors
///
/// Returns a [DecodeError] when the payload of a Model Collection Asset or of a
/// Model Asset does not decode.
fn edges(bundle: &Bundle, member: &BundleMember) -> Result<Vec<Edge>, DecodeError> {
    let id = member.id();
    if member.asset_type() == ModelCollectionAsset::TYPE {
        let collection: ModelCollectionAsset =
            bundle.load(AssetRef::new::<ModelCollectionAsset>(id))?;
        Ok(collection
            .models
            .iter()
            .map(|entry| Edge {
                slot: entry.name.clone(),
                target: entry.model.id(),
            })
            .collect())
    } else if member.asset_type() == ModelAsset::TYPE {
        let model: ModelAsset = bundle.load(AssetRef::new::<ModelAsset>(id))?;
        let mut edges = Vec::new();
        for (index, material) in model.materials.iter().enumerate() {
            let name = match model.material_names.get(index) {
                Some(name) => name.as_str(),
                None => "material",
            };
            for (slot, reference) in [
                ("base_color_map", material.base_color_map),
                ("metallic_roughness_map", material.metallic_roughness_map),
                ("normal_map", material.normal_map),
                ("occlusion_map", material.occlusion_map),
                ("emissive_map", material.emissive_map),
            ] {
                if let Some(reference) = reference {
                    edges.push(Edge {
                        slot: format!("{name}/{slot}"),
                        target: reference.id(),
                    });
                }
            }
        }
        Ok(edges)
    } else {
        Ok(Vec::new())
    }
}

/// Returns the Members of `bundle` that reference the Member `id`, each with the
/// slot that reaches it.
fn referrers<'a>(
    bundle: &Bundle,
    id: AssetId,
    members: &'a [BundleMember],
) -> Vec<(&'a BundleMember, String)> {
    let mut found = Vec::new();
    for member in members {
        if let Ok(edges) = edges(bundle, member) {
            for edge in edges {
                if edge.target == id {
                    found.push((member, edge.slot));
                }
            }
        }
    }
    found
}

/// Returns the report of one Member.
///
/// # Errors
///
/// Returns a [ToolError] when a Bundle Config of the project does not list.
fn detail(
    project: &Project,
    bundle: &Bundle,
    member: &BundleMember,
    members: &[BundleMember],
) -> Result<String, ToolError> {
    let mut text = String::new();
    let storage = member.storage();
    text.push_str(&format!("asset  {}\n", display(member)));
    text.push_str(&format!("id  {}\n", member.id()));
    text.push_str(&format!("type  {}\n", type_label(member.asset_type())));
    text.push_str(&format!("version  {}\n", member.version()));
    text.push_str(&format!(
        "storage  {}  stored {}  uncompressed {}\n",
        match storage {
            Storage::Stored { .. } => "stored",
            Storage::Zstd { .. } => "zstd",
        },
        storage.stored_size(),
        storage.uncompressed_size()
    ));

    text.push_str("payload\n");
    match view::fields(bundle, member) {
        Ok(fields) => {
            for (name, value) in fields {
                text.push_str(&format!("  {name}  {value}\n"));
            }
        }
        Err(error) => text.push_str(&format!("  the payload does not decode: {error}\n")),
    }

    let parents = referrers(bundle, member.id(), members);
    match settings(project, member.id())? {
        Some(settings) => text.push_str(&settings),
        None => match parents.first() {
            Some((parent, slot)) => {
                text.push_str(&format!("requested by  {} via {slot}\n", display(parent)));
                text.push_str(
                    "settings  none: a processor requested this Member, so no Bundle Config declares it\n",
                );
            }
            None => text.push_str("settings  none: no Bundle Config declares this Member\n"),
        },
    }

    text.push_str("references\n");
    match edges(bundle, member) {
        Ok(edges) if edges.is_empty() => text.push_str("  none\n"),
        Ok(edges) => {
            for edge in edges {
                text.push_str(&format!(
                    "  {}: {}  {}\n",
                    edge.slot,
                    edge.target,
                    type_of(bundle, edge.target)
                ));
            }
        }
        Err(_) => text.push_str("  unknown: the payload does not decode\n"),
    }

    text.push_str("referenced by\n");
    if parents.is_empty() {
        text.push_str("  none\n");
    }
    for (parent, slot) in parents {
        text.push_str(&format!("  {} via {slot}\n", display(parent)));
    }
    Ok(text)
}

/// Returns the Processor Settings that the Bundle Config of the project declares
/// for the Root Asset `id`, or `None` when no config declares it.
///
/// # Errors
///
/// Returns a [ToolError] when the config tree does not list.
fn settings(project: &Project, id: AssetId) -> Result<Option<String>, ToolError> {
    let registry = ProcessorRegistry::new();
    for (config, _) in project.plans()? {
        let Ok(loaded) = BundleConfig::load(project.vfs(), &config) else {
            continue;
        };
        let Ok(roots) = loaded.roots(&registry) else {
            continue;
        };
        if let Some(root) = roots.iter().find(|root| root.id() == id) {
            return Ok(Some(format!(
                "settings  {} root {}  {}\n",
                config,
                root.name(),
                root.settings().canonical()
            )));
        }
    }
    Ok(None)
}

/// Returns the asset type of the Member `id` as the report names it, or the
/// Asset Type Id when the form holds no such Member.
fn type_of(bundle: &Bundle, id: AssetId) -> String {
    bundle
        .members()
        .iter()
        .find(|member| member.id() == id)
        .map_or_else(
            || String::from("no Member holds this Asset Id"),
            |member| type_label(member.asset_type()),
        )
}

/// Returns the name of the Member, or its Asset Id when no name reaches it.
fn display(member: &BundleMember) -> String {
    match member.name() {
        Some(name) => name.to_owned(),
        None => member.id().to_string(),
    }
}

/// Returns the text of one Member: its name or its Asset Id, its asset type, and
/// its Asset Id when a name reached it.
fn label(member: &BundleMember) -> String {
    let mut text = display(member);
    text.push_str("  ");
    text.push_str(&type_label(member.asset_type()));
    if member.name().is_some() {
        text.push_str("  ");
        text.push_str(&member.id().to_string());
    }
    text
}

/// Returns the line of one Member of the tree, below the slot `slot` and at
/// `depth` levels of indentation.
fn row(member: &BundleMember, slot: Option<&str>, depth: usize) -> String {
    let mut text = "  ".repeat(depth);
    if let Some(slot) = slot {
        text.push_str(slot);
        text.push_str(": ");
    }
    text.push_str(&label(member));
    text
}

/// Returns the name of the asset type that `asset_type` marks, or the Asset Type
/// Id when the tool holds no name for it.
fn type_label(asset_type: Uuid) -> String {
    let name = if asset_type == ImageAsset::TYPE {
        "Image Asset"
    } else if asset_type == ShaderAsset::TYPE {
        "Shader Asset"
    } else if asset_type == AudioAsset::TYPE {
        "Audio Asset"
    } else if asset_type == ModelAsset::TYPE {
        "Model Asset"
    } else if asset_type == ModelCollectionAsset::TYPE {
        "Model Collection Asset"
    } else {
        return asset_type.to_string();
    };
    String::from(name)
}

/// Appends every line of `lines` and the newline that ends it to `text`.
fn push(text: &mut String, lines: Vec<String>) {
    for line in lines {
        text.push_str(&line);
        text.push('\n');
    }
}
