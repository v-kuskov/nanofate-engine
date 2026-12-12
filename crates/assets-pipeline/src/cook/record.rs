// SPDX-License-Identifier: GPL-3.0-or-later

//! The Bundle Record: the rows that tell a second cook of a Debug Bundle which
//! Members it keeps, and the freshness rule that decides it.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    time::Duration,
};

use assets::{AssetId, SourceHash, file::Part, source_hash};
use parking_lot::Mutex;
use rusqlite::{Connection, OptionalExtension, params, params_from_iter};
use uuid::Uuid;
use vfs::{Vfs, VfsPath};

use super::{CookMode, path::child};
use crate::processor::PROCESSOR_VERSION;

/// Name of the file that holds the Bundle Record of a Debug Bundle.
pub(super) const FILE: &str = "bundle.db";

/// Version of the tables of the Bundle Record, which a cook of another version
/// rebuilds.
const FORMAT_VERSION: u32 = 1;

/// Meta key of the Cook Mode that wrote the record.
const MODE: &str = "mode";

/// Meta key of the version of the processors that packed the Members.
const PROCESSOR: &str = "processor_version";

/// Meta key of the version of the tables.
const FORMAT: &str = "format_version";

/// Meta key of the mark of a cook that did not commit.
const DIRTY: &str = "dirty";

/// The tables of the Bundle Record.
///
/// An Asset Id and a Source Hash are text of 32 lowercase hex characters, so a
/// row reads as the file name of its Debug Mode Asset, the Name Index holds the
/// same spelling, and a check refuses a value that no file name can match.
const SCHEMA: &str = "\
CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS member (
  id         TEXT PRIMARY KEY CHECK (length(id) = 32 AND id NOT GLOB '*[^0-9a-f]*'),
  type_id    TEXT NOT NULL,
  version    INTEGER NOT NULL,
  name       TEXT,
  updated_at INTEGER NOT NULL DEFAULT (unixepoch())
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS member_source (
  member TEXT NOT NULL REFERENCES member(id) ON DELETE CASCADE,
  path   TEXT NOT NULL,
  hash   TEXT NOT NULL CHECK (length(hash) = 32 AND hash NOT GLOB '*[^0-9a-f]*'),
  PRIMARY KEY (member, path)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS member_source_by_path ON member_source(path);

CREATE TABLE IF NOT EXISTS dependency (
  member     TEXT NOT NULL REFERENCES member(id) ON DELETE CASCADE,
  dependency TEXT NOT NULL REFERENCES member(id) ON DELETE CASCADE,
  PRIMARY KEY (member, dependency),
  CHECK (member <> dependency)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS dependency_by_target ON dependency(dependency);
";

/// The tables of the Bundle Record, dropped in the order of their references.
const DROP: &str = "\
DROP TABLE IF EXISTS dependency;
DROP TABLE IF EXISTS member_source;
DROP TABLE IF EXISTS member;
DROP TABLE IF EXISTS meta;
";

/// The identity of a cook that the Bundle Record must name for the cook to trust
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Header {
    /// The Cook Mode of the cook.
    mode: CookMode,
    /// The version of the processors that packed the Members.
    processor: u32,
}

impl Header {
    /// Returns the header of a cook in `mode` under the processors of this crate.
    pub(super) fn of(mode: CookMode) -> Self {
        Self {
            mode,
            processor: PROCESSOR_VERSION,
        }
    }
}

/// What a Bundle Record says of the cook that wrote it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stored {
    /// The version of the tables of the record.
    format: u32,
    /// The cook that wrote the rows.
    header: Header,
}

/// The Bundle Record of one Debug Bundle: the rows that the last cook wrote, and
/// the rule that tells this cook which Members those rows hold.
///
/// A record that does not open, does not name this cook, or was left dirty keeps
/// nothing, so the cook packs every Member of its Bundle. The record is a cache of
/// what the last cook wrote: a failure of it costs one cook and never a Bundle.
pub(crate) struct Record {
    /// The Output Tree that holds the Debug Bundle.
    vfs: Arc<Vfs>,
    /// The Debug Bundle that this record belongs to.
    directory: VfsPath,
    /// The open database, which one Task of one Bundle reaches at a time.
    connection: Mutex<Connection>,
    /// Whether the record holds the Members of this cook as current.
    trusted: bool,
    /// The Source Hash of every file that this cook hashed, so one file hashes
    /// once.
    hashes: Arc<Hashes>,
    /// The rows of the Members that this cook packed.
    rows: Mutex<Vec<Row>>,
    /// The name that this cook gives every Member that it kept.
    kept_names: Mutex<BTreeMap<AssetId, Option<String>>>,
    /// The Members that every Member that this cook packed was packed from.
    edges: Mutex<BTreeMap<AssetId, BTreeSet<AssetId>>>,
}

impl Record {
    /// Opens the Bundle Record of the Debug Bundle at `directory`, which must name
    /// the cook that `header` names for the cook to trust its rows.
    ///
    /// Returns `None` when the Output Tree holds no physical directory, because a
    /// record is a database that a library opens itself. A cook over such a tree
    /// keeps no record and packs every Member.
    pub(super) fn open(vfs: &Arc<Vfs>, directory: &VfsPath, header: Header) -> Option<Self> {
        let root = vfs.directory(directory)?;
        if let Err(error) = vfs.create_dir(directory) {
            log::warn!(
                "the cook keeps no Bundle Record of {directory}, because its directory does not create: {error}"
            );
            return None;
        }

        let connection = match Connection::open(root.join(FILE)) {
            Ok(connection) => connection,
            Err(error) => {
                log::warn!("the cook keeps no Bundle Record of {directory}: {error}");
                return None;
            }
        };
        if let Err(error) = configure(&connection) {
            log::warn!(
                "the Bundle Record of {directory} does not hold the settings of a cook: {error}"
            );
            return None;
        }

        let mut record = Self {
            vfs: Arc::clone(vfs),
            directory: directory.clone(),
            connection: Mutex::new(connection),
            trusted: false,
            hashes: Arc::new(Hashes::new()),
            rows: Mutex::new(Vec::new()),
            kept_names: Mutex::new(BTreeMap::new()),
            edges: Mutex::new(BTreeMap::new()),
        };
        record.prepare(header);
        Some(record)
    }

    /// Returns this record, hashing every file that it meets into `hashes`.
    ///
    /// A cook gives every Bundle Record of the cook the one set, so a file that
    /// two Members of two Bundles read hashes once.
    pub(super) fn with_hashes(mut self, hashes: Arc<Hashes>) -> Self {
        self.hashes = hashes;
        self
    }

    /// Creates the tables of the record, and reads whether this cook trusts the
    /// rows that it holds.
    fn prepare(&mut self, header: Header) {
        match self.load(header) {
            Ok(trusted) => self.trusted = trusted,
            Err(error) => log::warn!(
                "the Bundle Record of {} does not read: {error}",
                self.directory
            ),
        }
    }

    /// Creates the tables of a record that holds none, and returns whether this
    /// cook trusts the rows that it holds.
    ///
    /// A record of another format rebuilds its tables, a record of another Cook
    /// Mode or another processor version loses every row, and a record that a cook
    /// left dirty is not trusted.
    fn load(&self, header: Header) -> rusqlite::Result<bool> {
        let connection = self.connection.lock();
        connection.execute_batch(SCHEMA)?;
        let trusted = match stored(&connection)? {
            Some(stored) if stored.format != FORMAT_VERSION => {
                rebuild(&connection, header)?;
                false
            }
            Some(stored) if stored.header == header => true,
            Some(_) | None => {
                drop_rows(&connection)?;
                write_header(&connection, header)?;
                false
            }
        };
        Ok(trusted && !dirty(&connection)?)
    }

    /// Returns whether the record holds the Member of `id` as current.
    ///
    /// A Member is current when its row exists, its Debug Mode Asset exists, every
    /// file that it was packed from hashes the same as the record says, and the
    /// record names this cook.
    pub(crate) fn current(&self, id: AssetId) -> bool {
        if !self.trusted {
            return false;
        }

        let sources = match self.sources(id) {
            Some(sources) if !sources.is_empty() => sources,
            _ => return false,
        };
        if !self.exists(id) {
            return false;
        }

        sources
            .into_iter()
            .all(|(path, hash)| self.hash(&path).is_some_and(|now| now.to_string() == hash))
    }

    /// Returns the name that the record holds for every Member of `ids` that
    /// carries one.
    ///
    /// A cook that does not trust the record names nothing, because it keeps no
    /// Member.
    pub(super) fn names(&self, ids: &BTreeSet<AssetId>) -> Vec<(String, AssetId)> {
        if !self.trusted {
            return Vec::new();
        }

        let connection = self.connection.lock();
        let mut names = Vec::new();
        for id in ids {
            let stored: Option<String> = connection
                .query_row(
                    "SELECT name FROM member WHERE id = ?1",
                    params![id.to_string()],
                    |row| row.get(0),
                )
                .optional()
                .ok()
                .flatten();
            if let Some(name) = stored {
                names.push((name, *id));
            }
        }
        names
    }

    /// Records that this cook packed the Member of `id` from `sources`.
    pub(super) fn packed<'a>(
        &self,
        id: AssetId,
        part: &Part,
        sources: impl IntoIterator<Item = &'a VfsPath>,
    ) {
        let sources = sources
            .into_iter()
            .filter_map(|path| self.hash(path).map(|hash| (path.clone(), hash.to_string())))
            .collect();
        self.rows.lock().push(Row {
            id,
            type_id: part.asset_type(),
            version: part.type_version(),
            name: part.name().map(String::from),
            sources,
        });
    }

    /// Records that the Member of `member` was packed from the Member of
    /// `dependency`.
    ///
    /// A cook that keeps a Member asks nothing of the processors, so the edges of
    /// a kept Member are the ones that the last cook recorded.
    pub(crate) fn dependency(&self, member: AssetId, dependency: AssetId) {
        self.edges
            .lock()
            .entry(member)
            .or_default()
            .insert(dependency);
    }

    /// Records that this cook kept the Member of `id`, under `name` when the plan
    /// gives it one.
    pub(super) fn kept(&self, id: AssetId, name: Option<&str>) {
        self.kept_names.lock().insert(id, name.map(String::from));
    }

    /// Writes the dirty mark, in its own transaction, before the cook writes the
    /// first file of its Bundle.
    ///
    /// A cook that stops before it commits leaves the mark in place, so the next
    /// cook packs every Member instead of trusting a row that a newer file
    /// overtook.
    pub(super) fn mark_dirty(&self) {
        let connection = self.connection.lock();
        let result = connection.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
            params![DIRTY, "1"],
        );
        if let Err(error) = result {
            log::warn!(
                "the Bundle Record of {} does not mark itself dirty: {error}",
                self.directory
            );
        }
    }

    /// Writes the rows of this cook in one transaction, and clears the dirty mark.
    pub(super) fn commit(&self) {
        if let Err(error) = self.write() {
            log::warn!(
                "the Bundle Record of {} does not commit: {error}",
                self.directory
            );
        }
    }

    /// Writes the rows of the Members that this cook packed, the Dependency Edges
    /// of those Members, the names that it gave the Members that it kept, and the
    /// end of the cook, in one transaction.
    fn write(&self) -> rusqlite::Result<()> {
        let rows = std::mem::take(&mut *self.rows.lock());
        let kept = std::mem::take(&mut *self.kept_names.lock());
        let edges = std::mem::take(&mut *self.edges.lock());

        let mut connection = self.connection.lock();
        let transaction = connection.transaction()?;
        for row in &rows {
            transaction.execute(
                "INSERT OR REPLACE INTO member (id, type_id, version, name) VALUES (?1, ?2, ?3, ?4)",
                params![
                    row.id.to_string(),
                    row.type_id.simple().to_string(),
                    row.version,
                    row.name.as_deref()
                ],
            )?;
            for (path, hash) in &row.sources {
                transaction.execute(
                    "INSERT OR REPLACE INTO member_source (member, path, hash) VALUES (?1, ?2, ?3)",
                    params![row.id.to_string(), path.as_str(), hash],
                )?;
            }
        }
        // A Member that this cook packed was packed from the Members that its
        // processor asked for, so its edges are the ones that it asked for now.
        // A Member that this cook kept asked for nothing, and its edges stand.
        for row in &rows {
            transaction.execute(
                "DELETE FROM dependency WHERE member = ?1",
                params![row.id.to_string()],
            )?;
            for dependency in edges.get(&row.id).into_iter().flatten() {
                transaction.execute(
                    "INSERT INTO dependency (member, dependency)
                     SELECT ?1, ?2
                     WHERE ?1 <> ?2
                       AND EXISTS (SELECT 1 FROM member WHERE id = ?1)
                       AND EXISTS (SELECT 1 FROM member WHERE id = ?2)",
                    params![row.id.to_string(), dependency.to_string()],
                )?;
            }
        }
        for (id, name) in &kept {
            if let Some(name) = name {
                transaction.execute(
                    "UPDATE member SET name = ?1 WHERE id = ?2",
                    params![name, id.to_string()],
                )?;
            }
        }
        transaction.execute("DELETE FROM meta WHERE key = ?1", params![DIRTY])?;
        transaction.commit()
    }

    /// Returns the Members that the Root Assets of `roots` reach through the
    /// Dependency Edges, as the record holds them and as this cook writes them.
    ///
    /// The edges of a Member that this cook packed are the ones that it asked for
    /// now, so the edges that the record holds for it are the ones that this cook
    /// replaces. A Member that this cook kept asked for nothing, so the edges of
    /// its subtree stand as the last cook recorded them.
    ///
    /// Returns `None` when the record does not read its edges, so a cook of a
    /// record that it cannot read removes nothing.
    pub(super) fn reached(&self, roots: &BTreeSet<AssetId>) -> Option<BTreeSet<AssetId>> {
        let mut edges = match self.stored_edges() {
            Ok(edges) => edges,
            Err(error) => {
                log::warn!(
                    "the Bundle Record of {} does not read its Dependency Edges: {error}",
                    self.directory
                );
                return None;
            }
        };
        for row in self.rows.lock().iter() {
            edges.remove(&row.id);
        }
        for (member, dependencies) in self.edges.lock().iter() {
            edges.entry(*member).or_default().extend(dependencies);
        }
        Some(closure(roots, &edges))
    }

    /// Removes the row of every Member that `reached` does not hold, and then the
    /// Debug Mode Asset of every Member that holds no row.
    ///
    /// A Member that a Bundle Config no longer requests reaches no root, so it
    /// leaves no row, no file and no name. A Member that a root reaches through an
    /// edge stays, however deep the edge lies.
    ///
    /// The rows go before the files, so a deletion that stops between the two
    /// leaves a file that the next cook removes, because a Debug Mode Asset whose
    /// row is gone is the file that the next cook meets.
    pub(super) fn retain(&self, reached: &BTreeSet<AssetId>) {
        let rows = match self.prune(reached) {
            Ok(rows) => rows,
            Err(error) => {
                log::warn!(
                    "the Bundle Record of {} does not remove the Members that no root reaches: {error}",
                    self.directory
                );
                return;
            }
        };
        self.remove_unreached(&rows);
    }

    /// Removes the row of every Member outside `reached` in one transaction, and
    /// returns the Asset Ids that still hold a row.
    fn prune(&self, reached: &BTreeSet<AssetId>) -> rusqlite::Result<BTreeSet<String>> {
        let placeholders = vec!["?"; reached.len()].join(", ");
        let statement = format!("DELETE FROM member WHERE id NOT IN ({placeholders})");
        let ids: Vec<String> = reached.iter().map(ToString::to_string).collect();

        let mut connection = self.connection.lock();
        let transaction = connection.transaction()?;
        transaction.execute(&statement, params_from_iter(ids))?;
        let rows = ids_of(&transaction)?;
        transaction.commit()?;
        Ok(rows)
    }

    /// Removes the Debug Mode Asset of every Member that `rows` do not name.
    ///
    /// A file of the Debug Bundle that is not named by an Asset Id is the Name
    /// Index or the Bundle Record, and it stays.
    fn remove_unreached(&self, rows: &BTreeSet<String>) {
        let entries = match self.vfs.read_dir(&self.directory) {
            Ok(entries) => entries,
            Err(error) => {
                log::warn!(
                    "the Debug Bundle {} does not list, so no Debug Mode Asset of it removes: {error}",
                    self.directory
                );
                return;
            }
        };

        for entry in entries {
            if entry.is_dir
                || rows.contains(&entry.name)
                || !assets::debug::names_member(&entry.name)
            {
                continue;
            }
            let path = match child(&self.directory, &entry.name) {
                Ok(path) => path,
                Err(error) => {
                    log::warn!(
                        "a Debug Mode Asset of {} does not name a path: {error}",
                        self.directory
                    );
                    continue;
                }
            };
            if let Err(error) = self.vfs.remove(&path) {
                log::warn!(
                    "the Debug Mode Asset {path} stays, because it does not remove: {error}"
                );
            }
        }
    }

    /// Returns the Dependency Edges that the record holds, by Member.
    fn stored_edges(&self) -> rusqlite::Result<BTreeMap<AssetId, BTreeSet<AssetId>>> {
        let connection = self.connection.lock();
        let mut statement = connection.prepare("SELECT member, dependency FROM dependency")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;

        let mut edges: BTreeMap<AssetId, BTreeSet<AssetId>> = BTreeMap::new();
        for row in rows {
            let (member, dependency) = row?;
            let (Some(member), Some(dependency)) =
                (AssetId::from_hex(&member), AssetId::from_hex(&dependency))
            else {
                continue;
            };
            edges.entry(member).or_default().insert(dependency);
        }
        Ok(edges)
    }

    /// Returns the files that the record says the Member of `id` was packed from,
    /// and `None` when the record holds no row for it.
    fn sources(&self, id: AssetId) -> Option<Vec<(VfsPath, String)>> {
        let connection = self.connection.lock();
        let member = id.to_string();

        let row: Option<i64> = connection
            .query_row(
                "SELECT 1 FROM member WHERE id = ?1",
                params![member],
                |row| row.get(0),
            )
            .optional()
            .ok()?;
        row?;

        let mut statement = connection
            .prepare("SELECT path, hash FROM member_source WHERE member = ?1")
            .ok()?;
        let rows = statement
            .query_map(params![member], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .ok()?;

        let mut sources = Vec::new();
        for row in rows {
            let (path, hash) = row.ok()?;
            sources.push((VfsPath::new(&path).ok()?, hash));
        }
        Some(sources)
    }

    /// Returns whether the Debug Bundle holds the Debug Mode Asset of `id`.
    fn exists(&self, id: AssetId) -> bool {
        match child(&self.directory, &id.to_string()) {
            Ok(path) => self.vfs.load(&path).is_ok(),
            Err(_) => false,
        }
    }

    /// Returns the Source Hash of `path`, and `None` when the file does not
    /// read.
    fn hash(&self, path: &VfsPath) -> Option<SourceHash> {
        self.hashes.of(&self.vfs, path)
    }
}

/// The Source Hash of every file that one cook hashed.
///
/// A file hashes once per cook, so two Members that read one file hash it once,
/// whichever Bundle of the cook holds them.
#[derive(Debug, Default)]
pub(super) struct Hashes {
    hashes: Mutex<BTreeMap<VfsPath, SourceHash>>,
}

impl Hashes {
    /// Creates a set that holds no hash.
    pub(super) fn new() -> Self {
        Self::default()
    }

    /// Returns the Source Hash of `path`, and `None` when the file does not
    /// read.
    ///
    /// The set holds its lock while it reads the file, so two Bundles that hash
    /// one file at once read it once: a second read would bake the file twice.
    pub(super) fn of(&self, vfs: &Vfs, path: &VfsPath) -> Option<SourceHash> {
        let mut hashes = self.hashes.lock();
        if let Some(hash) = hashes.get(path) {
            return Some(*hash);
        }
        let bytes = vfs.load(path).ok()?;
        let hash = source_hash(&bytes);
        hashes.insert(path.clone(), hash);
        Some(hash)
    }
}

/// One row of the `member` table that this cook writes.
struct Row {
    /// The Asset Id of the Member.
    id: AssetId,
    /// The Asset Type Id of its payload.
    type_id: Uuid,
    /// The version of its payload.
    version: u32,
    /// The name that the Name Index reaches it by.
    name: Option<String>,
    /// The files that it was packed from, with the Source Hash of each.
    sources: Vec<(VfsPath, String)>,
}

/// Sets the settings that one connection of the record works under.
///
/// A cook of one Bundle holds one connection, so two cooks of one Bundle finish
/// beside each other instead of failing on a lock.
fn configure(connection: &Connection) -> rusqlite::Result<()> {
    connection.busy_timeout(Duration::from_secs(5))?;
    connection.execute_batch(
        "PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA foreign_keys = ON;",
    )
}

/// Returns what the record says of the cook that wrote it, and `None` when it
/// holds no header.
fn stored(connection: &Connection) -> rusqlite::Result<Option<Stored>> {
    let Some(format) = value(connection, FORMAT)? else {
        return Ok(None);
    };
    let Some(mode) = value(connection, MODE)?.as_deref().and_then(mode_of) else {
        return Ok(None);
    };
    let Some(processor) = value(connection, PROCESSOR)?.and_then(|text| text.parse().ok()) else {
        return Ok(None);
    };
    Ok(Some(Stored {
        format: format.parse().map_err(|_| rusqlite::Error::InvalidQuery)?,
        header: Header { mode, processor },
    }))
}

/// Returns the value of the meta key `key`, and `None` when the record holds none.
fn value(connection: &Connection, key: &str) -> rusqlite::Result<Option<String>> {
    connection
        .query_row(
            "SELECT value FROM meta WHERE key = ?1",
            params![key],
            |row| row.get(0),
        )
        .optional()
}

/// Returns every Member that `roots` reach through `edges`.
fn closure(
    roots: &BTreeSet<AssetId>,
    edges: &BTreeMap<AssetId, BTreeSet<AssetId>>,
) -> BTreeSet<AssetId> {
    let mut reached = BTreeSet::new();
    let mut pending: Vec<AssetId> = roots.iter().copied().collect();
    while let Some(member) = pending.pop() {
        if !reached.insert(member) {
            continue;
        }
        if let Some(dependencies) = edges.get(&member) {
            pending.extend(dependencies);
        }
    }
    reached
}

/// Returns the Asset Ids of the Members that hold a row.
fn ids_of(connection: &Connection) -> rusqlite::Result<BTreeSet<String>> {
    let mut statement = connection.prepare("SELECT id FROM member")?;
    statement
        .query_map([], |row| row.get::<_, String>(0))?
        .collect()
}

/// Returns whether a cook left the record dirty, so its rows do not describe the
/// files of the Debug Bundle.
fn dirty(connection: &Connection) -> rusqlite::Result<bool> {
    Ok(value(connection, DIRTY)?.is_some())
}

/// Drops the tables of the record, creates them, and writes the header of
/// `header`.
fn rebuild(connection: &Connection, header: Header) -> rusqlite::Result<()> {
    connection.execute_batch(DROP)?;
    connection.execute_batch(SCHEMA)?;
    write_header(connection, header)
}

/// Drops every row of the record.
///
/// The sources and the Dependency Edges of a Member hang from its row, so the row
/// of every Member takes them with it.
fn drop_rows(connection: &Connection) -> rusqlite::Result<()> {
    connection.execute("DELETE FROM member", [])?;
    Ok(())
}

/// Writes the header of `header`, which names the cook that the rows belong to.
fn write_header(connection: &Connection, header: Header) -> rusqlite::Result<()> {
    let processor = header.processor.to_string();
    let format = FORMAT_VERSION.to_string();
    let mut statement =
        connection.prepare("INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)")?;
    statement.execute(params![MODE, mode_name(header.mode)])?;
    statement.execute(params![PROCESSOR, processor])?;
    statement.execute(params![FORMAT, format])?;
    Ok(())
}

/// Returns the text that the Bundle Record stores for `mode`.
fn mode_name(mode: CookMode) -> &'static str {
    match mode {
        CookMode::Release => "release",
        CookMode::Debug => "debug",
    }
}

/// Returns the Cook Mode that `name` spells, and `None` when it spells none.
fn mode_of(name: &str) -> Option<CookMode> {
    match name {
        "release" => Some(CookMode::Release),
        "debug" => Some(CookMode::Debug),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::{path::Path, sync::Arc};

    use assets::{AssetId, ModelCollectionAsset, file::Part};
    use vfs::{DirSource, MemorySource, Mount, MountPoint, Vfs, VfsPath};

    use super::{Header, Record};
    use crate::cook::CookMode;
    use crate::processor::PROCESSOR_VERSION;

    /// A VFS whose root is the physical directory of `root`, which a record needs.
    fn vfs_over(root: &Path) -> Arc<Vfs> {
        let source = DirSource::writable(root).expect("the directory opens");
        let mut builder =
            Vfs::builder("assets-pipeline-tests", "assets-pipeline").expect("the builder holds");
        builder.mount(Mount {
            point: MountPoint::new("/").expect("the mount point holds"),
            sources: vec![Arc::new(source)],
        });
        Arc::new(builder.build())
    }

    /// A VFS whose root is an in-memory source.
    fn memory_vfs() -> Arc<Vfs> {
        let source = Arc::new(MemorySource::new());
        let mut builder =
            Vfs::builder("assets-pipeline-tests", "assets-pipeline").expect("the builder holds");
        builder.mount(Mount {
            point: MountPoint::new("/").expect("the mount point holds"),
            sources: vec![source],
        });
        Arc::new(builder.build())
    }

    /// Returns the path of the Debug Bundle that a test records.
    fn directory() -> VfsPath {
        VfsPath::new("/assets/one").expect("the path holds")
    }

    /// Returns the Asset Id of the one Member that a test records.
    fn id() -> AssetId {
        AssetId::of(&[b"one"])
    }

    /// Returns the source file of the one Member that a test records.
    fn source() -> VfsPath {
        VfsPath::new("/content/one.gltf").expect("the path holds")
    }

    /// Returns the Debug Mode Asset of the one Member that a test records.
    fn asset() -> VfsPath {
        VfsPath::new(format!("/assets/one/{}", id())).expect("the path holds")
    }

    /// Returns the part of the one Member that a test records.
    fn part() -> Part {
        Part::new(&ModelCollectionAsset { models: Vec::new() }).expect("the payload packs")
    }

    /// Writes the source and the Debug Mode Asset of the one Member, and returns
    /// the record of a cook that packed it and committed.
    fn recorded(vfs: &Arc<Vfs>, header: Header) -> Record {
        vfs.save(&source(), b"content").expect("the source writes");
        vfs.save(&asset(), b"asset")
            .expect("the Debug Mode Asset writes");
        let record = Record::open(vfs, &directory(), header).expect("the record opens");
        record.mark_dirty();
        record.packed(id(), &part(), std::iter::once(&source()));
        record.commit();
        record
    }

    /// The record of a cook that packed the one Member holds it as current, so the
    /// next cook of the same Bundle keeps it.
    #[test]
    fn a_record_holds_the_member_of_an_unchanged_cook_as_current() {
        let root = tempfile::tempdir().expect("the directory holds");
        let vfs = vfs_over(root.path());
        recorded(&vfs, Header::of(CookMode::Debug));

        let record = Record::open(&vfs, &directory(), Header::of(CookMode::Debug))
            .expect("the record opens");
        assert!(
            record.current(id()),
            "a Member that the last cook packed from an unchanged source is current"
        );
    }

    /// A Member whose source hashes differently is not current, so the cook packs
    /// it again.
    #[test]
    fn a_member_whose_source_changed_is_not_current() {
        let root = tempfile::tempdir().expect("the directory holds");
        let vfs = vfs_over(root.path());
        recorded(&vfs, Header::of(CookMode::Debug));
        vfs.save(&source(), b"other").expect("the source writes");

        let record = Record::open(&vfs, &directory(), Header::of(CookMode::Debug))
            .expect("the record opens");
        assert!(
            !record.current(id()),
            "a Member whose source hashes differently is not current"
        );
    }

    /// A Member whose Debug Mode Asset is missing is not current, so the cook packs
    /// it again.
    #[test]
    fn a_member_whose_debug_mode_asset_is_missing_is_not_current() {
        let root = tempfile::tempdir().expect("the directory holds");
        let vfs = vfs_over(root.path());
        recorded(&vfs, Header::of(CookMode::Debug));
        vfs.remove(&asset()).expect("the Debug Mode Asset removes");

        let record = Record::open(&vfs, &directory(), Header::of(CookMode::Debug))
            .expect("the record opens");
        assert!(
            !record.current(id()),
            "a Member whose Debug Mode Asset is missing is not current"
        );
    }

    /// A record that names another Cook Mode keeps nothing, so a mode flip never
    /// serves an asset that the current mode did not write.
    #[test]
    fn a_record_of_another_cook_mode_keeps_nothing() {
        let root = tempfile::tempdir().expect("the directory holds");
        let vfs = vfs_over(root.path());
        recorded(&vfs, Header::of(CookMode::Debug));

        let record = Record::open(
            &vfs,
            &directory(),
            Header {
                mode: CookMode::Release,
                processor: PROCESSOR_VERSION,
            },
        )
        .expect("the record opens");
        assert!(
            !record.current(id()),
            "a record of another Cook Mode keeps nothing"
        );
    }

    /// A record that names another processor version keeps nothing, so a changed
    /// encoder never serves an asset that the current code did not write.
    #[test]
    fn a_record_of_another_processor_version_keeps_nothing() {
        let root = tempfile::tempdir().expect("the directory holds");
        let vfs = vfs_over(root.path());
        recorded(&vfs, Header::of(CookMode::Debug));

        let record = Record::open(
            &vfs,
            &directory(),
            Header {
                mode: CookMode::Debug,
                processor: PROCESSOR_VERSION + 1,
            },
        )
        .expect("the record opens");
        assert!(
            !record.current(id()),
            "a record of another processor version keeps nothing"
        );
    }

    /// A record that a cook left dirty keeps nothing, because a file that the
    /// stopped cook wrote may be newer than its row.
    #[test]
    fn a_record_that_a_cook_left_dirty_keeps_nothing() {
        let root = tempfile::tempdir().expect("the directory holds");
        let vfs = vfs_over(root.path());
        recorded(&vfs, Header::of(CookMode::Debug));

        let stopped = Record::open(&vfs, &directory(), Header::of(CookMode::Debug))
            .expect("the record opens");
        stopped.mark_dirty();
        drop(stopped);

        let record = Record::open(&vfs, &directory(), Header::of(CookMode::Debug))
            .expect("the record opens");
        assert!(
            !record.current(id()),
            "a record that a cook left dirty keeps nothing"
        );
    }

    /// A cook over a VFS that holds no physical directory keeps no record, so it
    /// packs every Member.
    #[test]
    fn a_memory_source_holds_no_record() {
        let vfs = memory_vfs();

        assert!(
            Record::open(&vfs, &directory(), Header::of(CookMode::Debug)).is_none(),
            "an in-memory source holds no Bundle Record"
        );
    }
}
