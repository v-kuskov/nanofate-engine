// SPDX-License-Identifier: GPL-3.0-or-later

//! The `inspect` command: the Member Tree of a Bundle, the flat table of its
//! Members, or one Member of it.

use std::{
    collections::{BTreeMap, BTreeSet},
    process::ExitCode,
};

use assets::{
    Asset, AssetId, AssetName, AudioAsset, Bundle, BundleMember, ImageAsset, ModelAsset,
    ModelCollectionAsset, ShaderAsset,
};
use assets_pipeline::bundle::BundleConfig;
use assets_pipeline::processor::ProcessorRegistry;
use assets_pipeline::validation::refs;
use serde::Serialize;
use uuid::Uuid;
use vfs::VfsPath;

use crate::json::{self, Form};
use crate::project::{Artifact, Forms, Project};
use crate::{ToolError, table, view};

/// The command that a document names.
const COMMAND: &str = "inspect";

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
    /// The Bundle Artifact to read.
    pub forms: Forms,
    /// Whether a Member that two parents reach prints once.
    pub dedup: bool,
    /// The view of the Bundle.
    pub view: View,
    /// The form of the output.
    pub form: Form,
}

/// What an inspection gives: the text that a person reads, and the document that
/// a machine reads.
struct Report {
    /// The text of the human report.
    text: String,
    /// The document of the machine-readable form.
    document: Document,
}

/// The one document that an inspection writes.
#[derive(Debug, Serialize)]
struct Document {
    /// The command that wrote the document.
    command: &'static str,
    /// The view that the command printed: `tree`, `table`, `both` or `member`.
    view: &'static str,
    /// The header of every Bundle Artifact that the command read.
    bundles: Vec<Section>,
    /// The rows of the Member Tree, of the member table, or of the two
    /// artifacts.
    rows: Vec<Row>,
    /// The Member that the command reports, when it reports one.
    member: Option<MemberView>,
}

/// The header of one Bundle Artifact: the artifact, the path, the member count
/// and the byte totals.
#[derive(Debug, Serialize)]
struct Section {
    /// The artifact that the command read.
    form: &'static str,
    /// The path that the command read.
    path: String,
    /// The number of Members of the form.
    members: usize,
    /// The stored bytes of every Member.
    stored: u64,
    /// The uncompressed bytes of every Member.
    uncompressed: u64,
}

/// One row of a report: a Member of the Member Tree, of the member table, or of
/// the two Bundle Artifacts.
#[derive(Debug, Serialize)]
struct Row {
    /// The depth of the Member below the Member that the tree started at.
    depth: usize,
    /// The slot that reached the Member, when a payload names it.
    slot: Option<String>,
    /// The mark that the two artifacts give the Member.
    mark: Option<&'static str>,
    /// The Asset Id of the Member, in 32 hex characters.
    id: String,
    /// The row that the tables of the artifact give, when the artifact holds the
    /// Member.
    #[serde(flatten)]
    member: Option<MemberRow>,
    /// What the report says about the Member beyond its row.
    note: Option<String>,
}

/// The row that the tables of a Bundle Artifact give for one Member, and that no
/// Asset Id alone gives.
///
/// The fields stand or fall together: an artifact that holds the Member answers
/// all of them, and an Asset Id that no artifact holds answers none of them. They
/// are one value for that reason, so a row cannot report a name without the
/// storage and the sizes that reach it.
#[derive(Debug, Serialize)]
struct MemberRow {
    /// The name of the Member, when a Bundle names it.
    name: Option<String>,
    /// The asset type of the Member.
    asset_type: String,
    /// The version of the Member.
    version: u32,
    /// The storage of the Member.
    storage: String,
    /// The stored size of the Member.
    stored: u64,
    /// The uncompressed size of the Member.
    uncompressed: u64,
}

/// The report of one Member: its identity, its payload fields, its Processor
/// Settings, the Members that it references and the Members that reference it.
#[derive(Debug, Serialize)]
struct MemberView {
    /// The Asset Id of the Member, in 32 hex characters.
    id: String,
    /// The name of the Member, when a Bundle names it.
    name: Option<String>,
    /// The asset type of the Member.
    asset_type: String,
    /// The version of the Member.
    version: u32,
    /// The storage of the Member.
    storage: String,
    /// The stored size of the Member.
    stored: u64,
    /// The uncompressed size of the Member.
    uncompressed: u64,
    /// The fields that the payload declares, which the tool reads by the asset
    /// type of the Member.
    fields: Vec<Field>,
    /// The reason that the payload does not decode, when it does not.
    decode_error: Option<String>,
    /// The Processor Settings of the Member.
    settings: Settings,
    /// The Members that the payload of the Member references.
    references: Vec<Reference>,
    /// The Members whose payload references the Member.
    referrers: Vec<Referrer>,
}

/// One field of the payload of a Member.
#[derive(Debug, Serialize)]
struct Field {
    /// The name of the field.
    name: String,
    /// The value of the field, as the view of the asset type spells it.
    value: String,
}

/// The Processor Settings of one Member.
#[derive(Debug, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
enum Settings {
    /// A Bundle Config declares the Member, and these are its settings.
    Declared {
        /// The Bundle Config that declares the Member.
        config: String,
        /// The Root Asset that the config names.
        root: String,
        /// The canonical Processor Settings of the Root Asset.
        canonical: String,
    },
    /// A processor requested the Member, so no Bundle Config declares it.
    Requested {
        /// The Member that requested it, and the slot that reached it.
        by: Referrer,
    },
    /// No Bundle Config declares the Member.
    None,
}

/// One Member that a payload references, and the slot that reaches it.
#[derive(Debug, Serialize)]
struct Reference {
    /// The slot that reached the Member.
    slot: String,
    /// The Asset Id of the Member, in 32 hex characters.
    id: String,
    /// The asset type of the Member, or what the report says when no Member
    /// holds the Asset Id.
    asset_type: String,
}

/// One Member that references another, and the slot that reaches it.
#[derive(Debug, Serialize)]
struct Referrer {
    /// The Asset Id of the Member, in 32 hex characters.
    id: String,
    /// The name of the Member, when a Bundle names it.
    name: Option<String>,
    /// The slot that reached the referenced Member.
    slot: String,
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
    let report = match request.asset {
        Some(asset) => member(project, request, asset)?,
        None => {
            let name = request
                .name
                .expect("the command line requires a name when no asset is named");
            let (_, path) = project.bundle(name)?;
            whole(project, request, &path)?
        }
    };
    match request.form {
        Form::Human => print!("{}", report.text),
        Form::Machine => json::write(&report.document),
    }
    Ok(ExitCode::SUCCESS)
}

/// Returns the report of one Bundle, or of both of its artifacts.
///
/// # Errors
///
/// Returns a [ToolError] when the artifact that the caller asks for does not lie
/// there, when a Bundle does not open, or when a path does not hold.
fn whole(project: &Project, request: &Request<'_>, path: &VfsPath) -> Result<Report, ToolError> {
    if request.forms == Forms::Both {
        return comparison(project, path);
    }

    let read = open(project, path, request.forms)?;
    let members = read.bundle.members();
    let section = Section::of(&read.bundle, read.artifact, &read.path);
    let rows: Vec<Row> = match request.view {
        View::Table => members
            .iter()
            .map(|member| Row::of(member, None, 0))
            .collect(),
        View::Tree => tree(&read.bundle, &members, request.dedup),
    };

    let mut text = section.text();
    text.push_str("\n\n");
    match request.view {
        View::Table => push(&mut text, table::lines(&members)),
        View::Tree => push(&mut text, rows.iter().map(Row::text).collect()),
    }

    Ok(Report {
        text,
        document: Document {
            command: COMMAND,
            view: match request.view {
                View::Table => "table",
                View::Tree => "tree",
            },
            bundles: vec![section],
            rows,
            member: None,
        },
    })
}

/// Prints the two artifacts of the Bundle at `path` side by side, marking every
/// Member whose payloads differ between them.
///
/// The mark compares the payloads that the two artifacts hold, which is the
/// payload as its processor wrote it and before storage, so two artifacts whose
/// bytes differ only in how the file stores them are the same payload.
///
/// # Errors
///
/// Returns a [ToolError] when an artifact does not lie there, when a Bundle does
/// not open, or when a path does not hold.
fn comparison(project: &Project, path: &VfsPath) -> Result<Report, ToolError> {
    let artifacts = Forms::Both.artifacts(project, path)?;
    let [file_artifact, debug_artifact] = artifacts.as_slice() else {
        unreachable!("both artifacts of a Bundle resolve together")
    };

    let file_at = file_artifact.path(path)?;
    let debug_at = debug_artifact.path(path)?;
    let file = Bundle::open(project.vfs(), &file_at).map_err(|source| ToolError::Unreadable {
        path: file_at.clone(),
        source: Box::new(source),
    })?;
    let debug = Bundle::open(project.vfs(), &debug_at).map_err(|source| ToolError::Unreadable {
        path: debug_at.clone(),
        source: Box::new(source),
    })?;
    let file_section = Section::of(&file, *file_artifact, &file_at);
    let debug_section = Section::of(&debug, *debug_artifact, &debug_at);

    let mut rows: BTreeMap<AssetId, (Option<BundleMember>, Option<BundleMember>)> = BTreeMap::new();
    for member in file.members() {
        let id = member.id();
        rows.entry(id).or_default().0 = Some(member);
    }
    for member in debug.members() {
        let id = member.id();
        rows.entry(id).or_default().1 = Some(member);
    }

    let mut marked = Vec::with_capacity(rows.len());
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
        let mut row = Row::of(&member, None, 0);
        row.mark = Some(mark);
        marked.push(row);
    }

    let mut text = file_section.text();
    text.push_str("\n\n");
    text.push_str(&debug_section.text());
    text.push_str("\n\n");
    push(&mut text, marked.iter().map(Row::text).collect());

    Ok(Report {
        text,
        document: Document {
            command: COMMAND,
            view: "both",
            bundles: vec![file_section, debug_section],
            rows: marked,
            member: None,
        },
    })
}

/// Prints one Member of the Bundle that `request` reaches, with its payload
/// fields, its Processor Settings, the Members that it references and the
/// Members that reference it.
///
/// # Errors
///
/// Returns a [ToolError] when the Member answers nothing, when a Bundle does not
/// open, or when a path does not hold.
fn member(project: &Project, request: &Request<'_>, asset: &str) -> Result<Report, ToolError> {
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

    let section = Section::of(&read.bundle, read.artifact, &read.path);
    let view = detail(project, &read.bundle, member, &members)?;

    let mut text = section.text();
    text.push_str("\n\n");
    text.push_str(&view.text());

    Ok(Report {
        text,
        document: Document {
            command: COMMAND,
            view: "member",
            bundles: vec![section],
            rows: Vec::new(),
            member: Some(view),
        },
    })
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
/// A Bundle that does not open may hold the Member that the command names, so the
/// search reports it rather than dropping it: a name is answered only when every
/// Bundle of the Output Tree that the search reached was readable.
///
/// # Errors
///
/// Returns a [ToolError] when no Bundle of the Output Tree holds the Member, when
/// two of them hold one of that name, and when a Bundle that the search could not
/// read may hold it.
fn search(
    project: &Project,
    request: &Request<'_>,
    asset: &str,
    id: Option<AssetId>,
) -> Result<Read, ToolError> {
    let mut hits = Vec::new();
    let mut unreadable = None;
    for path in project.bundles()? {
        let read = match open(project, &path, request.forms) {
            Ok(read) => read,
            // The artifact that the caller asks for does not lie at this path, so
            // the search reads no Member of it and the Bundle is no failure.
            Err(ToolError::NoArtifact { .. } | ToolError::Missing { .. }) => continue,
            Err(error) => {
                // A Bundle that does not open may hold the name, so the search
                // reports it rather than dropping it: a name that two Bundles
                // hold is refused, and an unreadable Bundle is one that may hold
                // it.
                unreadable.get_or_insert(error);
                continue;
            }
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
        if let Some(error) = unreadable {
            return Err(error);
        }
        return Err(match id {
            Some(id) => ToolError::NoId { id },
            None => ToolError::NoMember {
                name: AssetName::new(asset),
            },
        });
    };
    if id.is_none() {
        if let Some(second) = hits.next() {
            return Err(ToolError::NotUnique {
                name: AssetName::new(asset),
                first: first.path,
                second: second.path,
            });
        }
        if let Some(error) = unreadable {
            // The name reaches no other Bundle that the search read, and the
            // Bundle that it could not read may hold it, so the name is not
            // known to be unique.
            return Err(error);
        }
    }
    Ok(first)
}

/// Returns the Bundle that the command reads for the Bundle at `path`, with the
/// artifact and the path that it read.
///
/// # Errors
///
/// Returns a [ToolError] when the artifact that the caller asks for does not lie
/// in the Output Tree, or when the Bundle does not open.
fn open(project: &Project, path: &VfsPath, forms: Forms) -> Result<Read, ToolError> {
    let artifact = forms
        .artifacts(project, path)?
        .into_iter()
        .next()
        .expect("a form of a Bundle resolves at least one artifact");
    let read = artifact.path(path)?;
    let bundle = Bundle::open(project.vfs(), &read).map_err(|source| ToolError::Unreadable {
        path: read.clone(),
        source: Box::new(source),
    })?;
    Ok(Read {
        bundle,
        artifact,
        path: read,
    })
}

impl Section {
    /// Returns the header of `bundle`, which the command read from `artifact` at
    /// `path`.
    fn of(bundle: &Bundle, artifact: Artifact, path: &VfsPath) -> Self {
        let members = bundle.members();
        Self {
            form: artifact.name(),
            path: path.to_string(),
            members: members.len(),
            stored: members
                .iter()
                .map(|member| member.storage().stored_size())
                .sum(),
            uncompressed: members
                .iter()
                .map(|member| member.storage().uncompressed_size())
                .sum(),
        }
    }

    /// Returns the line that the human report prints for the header.
    fn text(&self) -> String {
        format!(
            "{}  {}  members {}  stored {}  uncompressed {}",
            self.form, self.path, self.members, self.stored, self.uncompressed
        )
    }
}

impl Row {
    /// Returns the row of `member`, at `depth` below the slot `slot`.
    fn of(member: &BundleMember, slot: Option<&str>, depth: usize) -> Self {
        let storage = member.storage();
        Self {
            depth,
            slot: slot.map(str::to_owned),
            mark: None,
            id: member.id().to_string(),
            member: Some(MemberRow {
                name: member.name().map(str::to_owned),
                asset_type: type_label(member.asset_type()),
                version: member.version(),
                storage: storage.to_string(),
                stored: storage.stored_size(),
                uncompressed: storage.uncompressed_size(),
            }),
            note: None,
        }
    }

    /// Returns the row of an Asset Id that no Member of the form holds.
    fn missing(id: AssetId, slot: Option<&str>, depth: usize) -> Self {
        Self {
            depth,
            slot: slot.map(str::to_owned),
            mark: None,
            id: id.to_string(),
            member: None,
            note: Some(String::from("no Member holds this Asset Id")),
        }
    }

    /// Returns the line that the human report prints for the row.
    fn text(&self) -> String {
        let mut text = "  ".repeat(self.depth);
        if let Some(slot) = &self.slot {
            text.push_str(slot);
            text.push_str(": ");
        }
        let name = self
            .member
            .as_ref()
            .and_then(|member| member.name.as_deref());
        text.push_str(name.unwrap_or(&self.id));
        if let Some(member) = &self.member {
            text.push_str("  ");
            text.push_str(&member.asset_type);
        }
        if name.is_some() {
            text.push_str("  ");
            text.push_str(&self.id);
        }
        if let Some(mark) = self.mark {
            text.push_str("  ");
            text.push_str(mark);
        }
        if let Some(note) = &self.note {
            text.push_str("  ");
            text.push_str(note);
        }
        text
    }
}

/// Returns the Member Tree of `bundle`: every Root Asset above the Members that
/// its payload references, each edge labelled with the slot that reached it.
///
/// A Member that two parents reach prints below both of them, and `dedup` prints
/// it once below the first parent that reaches it. A Member that no parent
/// reaches prints at the top, so the tree hides no Member.
fn tree(bundle: &Bundle, members: &[BundleMember], dedup: bool) -> Vec<Row> {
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
            tree.lines.push(Row::of(member, None, 0));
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
    /// The rows that the walk printed, in the order of the tree.
    lines: Vec<Row>,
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
            self.lines.push(Row::missing(id, slot, depth));
            return;
        };
        if self.dedup && !self.printed.insert(id) {
            return;
        }

        let mut row = Row::of(member, slot, depth);
        if branch.contains(&id) {
            row.note = Some(String::from("(the payload reaches this Member again)"));
            self.lines.push(row);
            return;
        }
        match refs(self.bundle, member) {
            Err(error) => {
                row.note = Some(format!("the payload does not decode: {error}"));
                self.lines.push(row);
            }
            Ok(references) => {
                self.lines.push(row);
                branch.insert(id);
                for (slot, reference) in references {
                    self.node(reference.id(), Some(&slot), depth + 1, branch);
                }
                branch.remove(&id);
            }
        }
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
        if let Ok(references) = refs(bundle, member) {
            for (slot, reference) in references {
                if reference.id() == id {
                    found.push((member, slot));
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
) -> Result<MemberView, ToolError> {
    let storage = member.storage();
    let parents = referrers(bundle, member.id(), members);
    let (fields, decode_error) = match view::fields(bundle, member) {
        Ok(fields) => (
            fields
                .into_iter()
                .map(|(name, value)| Field {
                    name: String::from(name),
                    value,
                })
                .collect(),
            None,
        ),
        Err(error) => (Vec::new(), Some(error.to_string())),
    };
    let references = match refs(bundle, member) {
        Ok(references) => references
            .into_iter()
            .map(|(slot, reference)| Reference {
                slot,
                asset_type: type_of(bundle, reference.id()),
                id: reference.id().to_string(),
            })
            .collect(),
        Err(_) => Vec::new(),
    };
    let settings = match settings(project, member.id())? {
        Some(settings) => settings,
        None => match parents.first() {
            Some((parent, slot)) => Settings::Requested {
                by: referrer(parent, slot),
            },
            None => Settings::None,
        },
    };

    Ok(MemberView {
        id: member.id().to_string(),
        name: member.name().map(str::to_owned),
        asset_type: type_label(member.asset_type()),
        version: member.version(),
        storage: storage.to_string(),
        stored: storage.stored_size(),
        uncompressed: storage.uncompressed_size(),
        fields,
        decode_error,
        settings,
        references,
        referrers: parents
            .iter()
            .map(|(parent, slot)| referrer(parent, slot))
            .collect(),
    })
}

impl MemberView {
    /// Returns the human report of the Member.
    fn text(&self) -> String {
        let mut text = String::new();
        text.push_str(&format!(
            "asset  {}\n",
            self.name.as_deref().unwrap_or(&self.id)
        ));
        text.push_str(&format!("id  {}\n", self.id));
        text.push_str(&format!("type  {}\n", self.asset_type));
        text.push_str(&format!("version  {}\n", self.version));
        text.push_str(&format!(
            "storage  {}  stored {}  uncompressed {}\n",
            self.storage, self.stored, self.uncompressed
        ));

        text.push_str("payload\n");
        match &self.decode_error {
            Some(error) => text.push_str(&format!("  the payload does not decode: {error}\n")),
            None => {
                for field in &self.fields {
                    text.push_str(&format!("  {}  {}\n", field.name, field.value));
                }
            }
        }

        match &self.settings {
            Settings::Declared {
                config,
                root,
                canonical,
            } => text.push_str(&format!("settings  {config} root {root}  {canonical}\n")),
            Settings::Requested { by } => {
                text.push_str(&format!("requested by  {} via {}\n", by.text(), by.slot));
                text.push_str(
                    "settings  none: a processor requested this Member, so no Bundle Config declares it\n",
                );
            }
            Settings::None => {
                text.push_str("settings  none: no Bundle Config declares this Member\n");
            }
        }

        text.push_str("references\n");
        if self.decode_error.is_some() {
            text.push_str("  unknown: the payload does not decode\n");
        } else if self.references.is_empty() {
            text.push_str("  none\n");
        } else {
            for reference in &self.references {
                text.push_str(&format!(
                    "  {}: {}  {}\n",
                    reference.slot, reference.id, reference.asset_type
                ));
            }
        }

        text.push_str("referenced by\n");
        if self.referrers.is_empty() {
            text.push_str("  none\n");
        }
        for referrer in &self.referrers {
            text.push_str(&format!("  {} via {}\n", referrer.text(), referrer.slot));
        }
        text
    }
}

impl Referrer {
    /// Returns the name of the Member, or its Asset Id when no name reaches it.
    fn text(&self) -> String {
        self.name.clone().unwrap_or_else(|| self.id.clone())
    }
}

/// Returns the Member that \`member\` is reached by through the slot \`slot\`.
fn referrer(member: &BundleMember, slot: &str) -> Referrer {
    Referrer {
        id: member.id().to_string(),
        name: member.name().map(str::to_owned),
        slot: slot.to_owned(),
    }
}

/// Returns the Processor Settings that the Bundle Config of the project declares
/// for the Root Asset `id`, or `None` when no config declares it.
///
/// # Errors
///
/// Returns a [ToolError] when the config tree does not list.
fn settings(project: &Project, id: AssetId) -> Result<Option<Settings>, ToolError> {
    let registry = ProcessorRegistry::new();
    for (config, _) in project.plans()? {
        let Ok(loaded) = BundleConfig::load(project.vfs(), &config) else {
            continue;
        };
        let Ok(roots) = loaded.roots(&registry) else {
            continue;
        };
        if let Some(root) = roots.iter().find(|root| root.id() == id) {
            return Ok(Some(Settings::Declared {
                config: config.to_string(),
                root: root.name().to_owned(),
                canonical: root.settings().canonical(),
            }));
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
