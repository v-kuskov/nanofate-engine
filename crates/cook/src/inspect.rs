// SPDX-License-Identifier: GPL-3.0-or-later

//! The `inspect` command: the Member Tree of a Bundle, the flat table of its
//! Members, or one Member of it.

use std::collections::{BTreeMap, BTreeSet};

use assets::{AssetId, AssetName, Bundle, BundleMember, MemberTree};
use assets_pipeline::processor::ProcessorRegistry;
use assets_pipeline::script::{ScriptBundle, ScriptPlan};
use serde::Serialize;
use uuid::Uuid;
use vfs::VfsPath;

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
}

/// The shape of an inspection: which report the document holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Shape {
    /// The Member Tree of one Bundle Artifact.
    Tree,
    /// The flat member table of one Bundle Artifact.
    Table,
    /// Both Bundle Artifacts of one Bundle, side by side.
    Both,
    /// One Member of a Bundle.
    Member,
}

/// The one document that an inspection writes.
#[derive(Debug, Serialize)]
pub struct Document {
    /// The command that wrote the document.
    command: &'static str,
    /// The shape of the inspection that the document reports.
    view: Shape,
    /// The header of every Bundle Artifact that the command read.
    bundles: Vec<Section>,
    /// The rows of the Member Tree, of the member table, or of the two
    /// artifacts.
    rows: Vec<Row>,
    /// The Member that the command reports, when it reports one.
    member: Option<MemberView>,
}

impl Document {
    /// Returns the command that wrote the document.
    #[must_use]
    pub fn command(&self) -> &'static str {
        self.command
    }

    /// Returns the shape of the inspection that the document reports.
    #[must_use]
    pub fn view(&self) -> Shape {
        self.view
    }

    /// Returns the header of every Bundle Artifact that the command read.
    #[must_use]
    pub fn bundles(&self) -> &[Section] {
        &self.bundles
    }

    /// Returns the rows of the Member Tree, of the member table, or of the two
    /// artifacts.
    #[must_use]
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Returns the Member that the command reports, when it reports one.
    #[must_use]
    pub fn member(&self) -> Option<&MemberView> {
        self.member.as_ref()
    }
}

/// The header of one Bundle Artifact: the artifact, the path, the member count
/// and the byte totals.
#[derive(Debug, Serialize)]
pub struct Section {
    /// The artifact that the command read.
    pub form: &'static str,
    /// The path that the command read.
    pub path: String,
    /// The number of Members of the form.
    pub members: usize,
    /// The stored bytes of every Member.
    pub stored: u64,
    /// The uncompressed bytes of every Member.
    pub uncompressed: u64,
}

/// One row of a report: a Member of the Member Tree, of the member table, or of
/// the two Bundle Artifacts.
#[derive(Debug, Serialize)]
pub struct Row {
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

impl Row {
    /// Returns the depth of the Member below the Member that the tree started
    /// at.
    #[must_use]
    pub fn depth(&self) -> usize {
        self.depth
    }

    /// Returns the slot that reached the Member, when a payload names it.
    #[must_use]
    pub fn slot(&self) -> Option<&str> {
        self.slot.as_deref()
    }

    /// Returns the mark that the two artifacts give the Member.
    #[must_use]
    pub fn mark(&self) -> Option<&'static str> {
        self.mark
    }

    /// Returns the Asset Id of the Member, in 32 hex characters.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Returns the row that the tables of the artifact give, when the artifact
    /// holds the Member.
    #[must_use]
    pub fn member(&self) -> Option<&MemberRow> {
        self.member.as_ref()
    }

    /// Returns what the report says about the Member beyond its row.
    #[must_use]
    pub fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }
}

/// The row that the tables of a Bundle Artifact give for one Member, and that no
/// Asset Id alone gives.
///
/// The fields stand or fall together: an artifact that holds the Member answers
/// all of them, and an Asset Id that no artifact holds answers none of them. They
/// are one value for that reason, so a row cannot report a name without the
/// storage and the sizes that reach it.
#[derive(Debug, Serialize)]
pub struct MemberRow {
    /// The name of the Member, when a Bundle names it.
    name: Option<String>,
    /// The asset type of the Member, as the Processor Registry labels it.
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

impl MemberRow {
    /// Returns the name of the Member, when a Bundle names it.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Returns the asset type of the Member, as the Processor Registry labels
    /// it.
    #[must_use]
    pub fn asset_type(&self) -> &str {
        &self.asset_type
    }

    /// Returns the version of the Member.
    #[must_use]
    pub fn version(&self) -> u32 {
        self.version
    }

    /// Returns the storage of the Member.
    #[must_use]
    pub fn storage(&self) -> &str {
        &self.storage
    }

    /// Returns the stored size of the Member.
    #[must_use]
    pub fn stored(&self) -> u64 {
        self.stored
    }

    /// Returns the uncompressed size of the Member.
    #[must_use]
    pub fn uncompressed(&self) -> u64 {
        self.uncompressed
    }
}

/// The report of one Member: its identity, its payload fields, its Processor
/// Settings, the Members that it references and the Members that reference it.
#[derive(Debug, Serialize)]
pub struct MemberView {
    /// The Asset Id of the Member, in 32 hex characters.
    pub id: String,
    /// The name of the Member, when a Bundle names it.
    pub name: Option<String>,
    /// The asset type of the Member.
    pub asset_type: String,
    /// The version of the Member.
    pub version: u32,
    /// The storage of the Member.
    pub storage: String,
    /// The stored size of the Member.
    pub stored: u64,
    /// The uncompressed size of the Member.
    pub uncompressed: u64,
    /// The fields that the payload declares, which the tool reads by the asset
    /// type of the Member.
    pub fields: Vec<Field>,
    /// The reason that the payload does not decode, when it does not.
    pub decode_error: Option<String>,
    /// The Processor Settings of the Member.
    pub settings: Settings,
    /// The Members that the payload of the Member references.
    pub references: Vec<Reference>,
    /// The Members whose payload references the Member.
    pub referrers: Vec<Referrer>,
}

/// One field of the payload of a Member.
#[derive(Debug, Serialize)]
pub struct Field {
    /// The name of the field.
    pub name: String,
    /// The value of the field, as the view of the asset type spells it.
    pub value: String,
}

/// The Processor Settings of one Member.
#[derive(Debug, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum Settings {
    /// The Asset Script declares the Member, and these are its settings.
    Declared {
        /// The Asset Script that declares the Member.
        script: String,
        /// The Root Asset that the script names.
        root: String,
        /// The canonical Processor Settings of the Root Asset.
        canonical: String,
    },
    /// A processor requested the Member, so no Root Declaration declares it.
    Requested {
        /// The Member that requested it, and the slot that reached it.
        by: Referrer,
    },
    /// No Root Declaration declares the Member.
    None,
}

/// One Member that a payload references, and the slot that reaches it.
#[derive(Debug, Serialize)]
pub struct Reference {
    /// The slot that reached the Member.
    pub slot: String,
    /// The Asset Id of the Member, in 32 hex characters.
    pub id: String,
    /// The asset type of the Member, or what the report says when no Member
    /// holds the Asset Id.
    pub asset_type: String,
}

/// One Member that references another, and the slot that reaches it.
#[derive(Debug, Serialize)]
pub struct Referrer {
    /// The Asset Id of the Member, in 32 hex characters.
    pub id: String,
    /// The name of the Member, when a Bundle names it.
    pub name: Option<String>,
    /// The slot that reached the referenced Member.
    pub slot: String,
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

/// The Asset Script plans of an inspection, executed once for each mode that
/// the inspection reads an artifact of.
struct Plans<'a> {
    project: &'a Project,
    registry: &'a ProcessorRegistry,
    plans: BTreeMap<bool, ScriptPlan>,
}

impl<'a> Plans<'a> {
    /// Returns the plans of `project`, executed for no mode yet.
    fn new(project: &'a Project, registry: &'a ProcessorRegistry) -> Self {
        Self {
            project,
            registry,
            plans: BTreeMap::new(),
        }
    }

    /// Returns the plan of the mode `debug`, executing the Asset Script for that
    /// mode when the inspection reads one artifact of it for the first time.
    fn get(&mut self, debug: bool) -> Result<&ScriptPlan, ToolError> {
        if !self.plans.contains_key(&debug) {
            let plan = self.project.script_plan(self.registry, debug)?;
            self.plans.insert(debug, plan);
        }
        Ok(self
            .plans
            .get(&debug)
            .expect("the plan of the mode is inserted"))
    }

    /// Returns an error when the Asset Script does not declare `name` in the
    /// plan of the mode `debug`.
    fn require(&mut self, debug: bool, name: &str) -> Result<(), ToolError> {
        if self.get(debug)?.bundle(name).is_none() {
            return Err(ToolError::UnknownBundle {
                name: name.to_owned(),
                script: self.project.script().clone(),
            });
        }
        Ok(())
    }
}

impl crate::json::Report for Document {
    fn text(&self) -> String {
        let mut text = self
            .bundles
            .iter()
            .map(Section::text)
            .collect::<Vec<String>>()
            .join("\n\n");
        text.push_str("\n\n");
        match self.view {
            Shape::Member => {
                let member = self
                    .member
                    .as_ref()
                    .expect("a member view holds the Member that it reports");
                text.push_str(&member.text());
            }
            Shape::Table => push(
                &mut text,
                table::lines(&self.rows, &ProcessorRegistry::new()),
            ),
            Shape::Tree | Shape::Both => push(&mut text, self.rows.iter().map(Row::text).collect()),
        }
        text
    }
}

/// Inspects what `request` asks for, and gives the document of the run.
///
/// # Errors
///
/// Returns a [ToolError] when a Bundle Name or an Asset Id answers nothing, when
/// a Bundle does not open, or when a path does not hold.
pub fn run(project: &Project, request: &Request<'_>) -> Result<Document, ToolError> {
    let registry = ProcessorRegistry::new();
    match request.asset {
        Some(asset) => member(project, request, asset, &registry),
        None => {
            let name = request
                .name
                .expect("the command line requires a name when no asset is named");
            whole(project, request, name, &registry)
        }
    }
}

/// Returns the document of one Bundle, or of both of its artifacts.
///
/// The Asset Script executes for the mode of each artifact that the inspection
/// reads, after the artifact resolves, so a `DEBUG`-dependent declaration
/// matches its artifact and no mode that the inspection reads not runs.
///
/// # Errors
///
/// Returns a [ToolError] when a Bundle Name or an Asset Id answers nothing, when
/// the artifact that the caller asks for does not lie there, when a Bundle does
/// not open, or when a path does not hold.
fn whole(
    project: &Project,
    request: &Request<'_>,
    name: &str,
    registry: &ProcessorRegistry,
) -> Result<Document, ToolError> {
    let bundle_name = crate::project::bundle_name(name)?;
    let path = project.output_path(&bundle_name)?;
    let mut plans = Plans::new(project, registry);
    let artifacts = match request.forms.artifacts(project, &path) {
        Ok(artifacts) => artifacts,
        Err(error) => {
            plans.require(fallback_debug(request.forms), name)?;
            return Err(error);
        }
    };
    if request.forms == Forms::Both {
        plans.require(false, name)?;
        plans.require(true, name)?;
        return comparison(project, &artifacts, &path, registry);
    }

    let artifact = artifacts
        .into_iter()
        .next()
        .expect("a form of a Bundle resolves at least one artifact");
    plans.require(artifact.is_debug(), name)?;
    let read = open_artifact(project, &path, artifact)?;
    let members = read.bundle.members();
    let section = Section::of(&read.bundle, read.artifact, &read.path);
    let (view, rows): (Shape, Vec<Row>) = match request.view {
        View::Table => (
            Shape::Table,
            members
                .iter()
                .map(|member| Row::of(member, None, 0, registry))
                .collect(),
        ),
        View::Tree => (
            Shape::Tree,
            tree(&read.bundle, &members, request.dedup, registry),
        ),
    };

    Ok(Document {
        command: COMMAND,
        view,
        bundles: vec![section],
        rows,
        member: None,
    })
}

/// Returns the mode whose plan checks a Bundle Name when the requested artifact
/// does not lie in the Output Tree.
const fn fallback_debug(forms: Forms) -> bool {
    matches!(forms, Forms::Debug)
}

/// Returns the document of the two artifacts of the Bundle at `path`, side by
/// side, with every Member whose payloads differ marked.
///
/// The mark compares the payloads that the two artifacts hold, which is the
/// payload as its processor wrote it and before storage, so two artifacts whose
/// bytes differ only in how the file stores them are the same payload.
///
/// # Errors
///
/// Returns a [ToolError] when an artifact does not lie there, when a Bundle does
/// not open, or when a path does not hold.
fn comparison(
    project: &Project,
    artifacts: &[Artifact],
    path: &VfsPath,
    registry: &ProcessorRegistry,
) -> Result<Document, ToolError> {
    let [file_artifact, debug_artifact] = artifacts else {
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
        let mut row = Row::of(&member, None, 0, registry);
        row.mark = Some(mark);
        marked.push(row);
    }

    Ok(Document {
        command: COMMAND,
        view: Shape::Both,
        bundles: vec![file_section, debug_section],
        rows: marked,
        member: None,
    })
}

/// Returns the document of one Member of the Bundle that `request` reaches, with
/// its payload fields, its Processor Settings, the Members that it references and
/// the Members that reference it.
///
/// # Errors
///
/// Returns a [ToolError] when the Member answers nothing, when a Bundle does not
/// open, or when a path does not hold.
fn member(
    project: &Project,
    request: &Request<'_>,
    asset: &str,
    registry: &ProcessorRegistry,
) -> Result<Document, ToolError> {
    let id = AssetId::from_hex(asset);
    let mut plans = Plans::new(project, registry);
    let read = match request.name {
        Some(name) => {
            let bundle_name = crate::project::bundle_name(name)?;
            let path = project.output_path(&bundle_name)?;
            let artifacts = match request.forms.artifacts(project, &path) {
                Ok(artifacts) => artifacts,
                Err(error) => {
                    plans.require(fallback_debug(request.forms), name)?;
                    return Err(error);
                }
            };
            let artifact = artifacts
                .into_iter()
                .next()
                .expect("a form of a Bundle resolves at least one artifact");
            plans.require(artifact.is_debug(), name)?;
            open_artifact(project, &path, artifact)?
        }
        None => search(project, request, asset, id, &mut plans)?,
    };
    let plan = plans.get(read.artifact.is_debug())?;
    let script = plan.bundles();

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
    let view = detail(project, &read.bundle, member, &members, registry, script)?;

    Ok(Document {
        command: COMMAND,
        view: Shape::Member,
        bundles: vec![section],
        rows: Vec::new(),
        member: Some(view),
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
    plans: &mut Plans<'_>,
) -> Result<Read, ToolError> {
    let mut hits = Vec::new();
    let mut unreadable = None;
    for path in project.bundles()? {
        let artifacts = match request.forms.artifacts(project, &path) {
            Ok(artifacts) => artifacts,
            // The artifact that the caller asks for does not lie at this path, so
            // the search reads no Member of it and the Bundle is no failure.
            Err(ToolError::NoArtifact { .. } | ToolError::Missing { .. }) => continue,
            Err(error) => return Err(error),
        };
        let artifact = artifacts
            .into_iter()
            .next()
            .expect("a form of a Bundle resolves at least one artifact");
        // The Asset Script executes for the mode of every artifact that the
        // search reads, and the plan supplies the settings of the Member that
        // the search answers.
        plans.get(artifact.is_debug())?;
        let read = match open_artifact(project, &path, artifact) {
            Ok(read) => read,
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

/// Returns the Bundle that the command reads for the artifact `artifact` of the
/// Bundle at `path`, with the artifact and the path that it read.
///
/// # Errors
///
/// Returns a [ToolError] when the Bundle does not open.
fn open_artifact(
    project: &Project,
    path: &VfsPath,
    artifact: Artifact,
) -> Result<Read, ToolError> {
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
    fn of(
        member: &BundleMember,
        slot: Option<&str>,
        depth: usize,
        registry: &ProcessorRegistry,
    ) -> Self {
        let storage = member.storage();
        Self {
            depth,
            slot: slot.map(str::to_owned),
            mark: None,
            id: member.id().to_string(),
            member: Some(MemberRow {
                name: member.name().map(str::to_owned),
                asset_type: type_label(registry, member.asset_type()),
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
fn tree(
    bundle: &Bundle,
    members: &[BundleMember],
    dedup: bool,
    registry: &ProcessorRegistry,
) -> Vec<Row> {
    let rows: BTreeMap<AssetId, &BundleMember> =
        members.iter().map(|member| (member.id(), member)).collect();
    let mut tree = Tree {
        tree: MemberTree::new(bundle),
        rows,
        registry,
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
            tree.lines.push(Row::of(member, None, 0, registry));
        }
    }
    tree.lines
}

/// The Member Tree of one Bundle, as the walk builds it.
struct Tree<'a> {
    /// The Member Tree whose refs the walk reads.
    tree: MemberTree<'a>,
    /// The row of every Member, by Asset Id.
    rows: BTreeMap<AssetId, &'a BundleMember>,
    /// The Processor Registry that labels the asset type of every row.
    registry: &'a ProcessorRegistry,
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

        let mut row = Row::of(member, slot, depth, self.registry);
        if branch.contains(&id) {
            row.note = Some(String::from("(the payload reaches this Member again)"));
            self.lines.push(row);
            return;
        }
        match self.tree.refs(member) {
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

/// Returns the Members of the tree that reference the Member `id`, each with the
/// slot that reaches it.
fn referrers<'a>(
    tree: &MemberTree,
    id: AssetId,
    members: &'a [BundleMember],
) -> Vec<(&'a BundleMember, String)> {
    let mut found = Vec::new();
    for member in members {
        if let Ok(references) = tree.refs(member) {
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
fn detail(
    project: &Project,
    bundle: &Bundle,
    member: &BundleMember,
    members: &[BundleMember],
    registry: &ProcessorRegistry,
    script: &[ScriptBundle],
) -> Result<MemberView, ToolError> {
    let storage = member.storage();
    let tree = MemberTree::new(bundle);
    let parents = referrers(&tree, member.id(), members);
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
    let references = match tree.refs(member) {
        Ok(references) => references
            .into_iter()
            .map(|(slot, reference)| Reference {
                slot,
                asset_type: type_of(registry, bundle, reference.id()),
                id: reference.id().to_string(),
            })
            .collect(),
        Err(_) => Vec::new(),
    };
    let settings = match settings(project, member.id(), script) {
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
        asset_type: type_label(registry, member.asset_type()),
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
                script,
                root,
                canonical,
            } => text.push_str(&format!("settings  {script} root {root}  {canonical}\n")),
            Settings::Requested { by } => {
                text.push_str(&format!("requested by  {} via {}\n", by.text(), by.slot));
                text.push_str(
                    "settings  none: a processor requested this Member, so no Root Declaration declares it\n",
                );
            }
            Settings::None => {
                text.push_str("settings  none: no Root Declaration declares this Member\n");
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

/// Returns the Processor Settings that the Asset Script declares for the Root
/// Asset `id`, or `None` when no Root Declaration declares it.
fn settings(project: &Project, id: AssetId, script: &[ScriptBundle]) -> Option<Settings> {
    let path = project.script().to_string();
    for bundle in script {
        if let Some(root) = bundle.roots().iter().find(|root| root.id() == id) {
            return Some(Settings::Declared {
                script: path,
                root: root.name().to_owned(),
                canonical: root.settings().canonical(),
            });
        }
    }
    None
}

/// Returns the asset type of the Member `id` as the report names it, or the
/// Asset Type Id when the form holds no such Member.
fn type_of(registry: &ProcessorRegistry, bundle: &Bundle, id: AssetId) -> String {
    bundle
        .members()
        .iter()
        .find(|member| member.id() == id)
        .map_or_else(
            || String::from("no Member holds this Asset Id"),
            |member| type_label(registry, member.asset_type()),
        )
}

/// Returns the name of the asset type that `asset_type` marks, as the Processor
/// Registry names it, or the Asset Type Id when no processor writes that type.
fn type_label(registry: &ProcessorRegistry, asset_type: Uuid) -> String {
    registry
        .entries()
        .find(|entry| entry.asset_type() == asset_type)
        .map_or_else(
            || asset_type.to_string(),
            |entry| String::from(entry.label()),
        )
}

/// Appends every line of `lines` and the newline that ends it to `text`.
fn push(text: &mut String, lines: Vec<String>) {
    for line in lines {
        text.push_str(&line);
        text.push('\n');
    }
}
