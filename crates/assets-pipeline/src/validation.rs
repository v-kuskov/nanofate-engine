// SPDX-License-Identifier: GPL-3.0-or-later

//! The Bundle Defects of a Bundle: the checks that tell whether a Bundle is
//! sound, and whether the sources of its Members are current.
//!
//! A Bundle is sound when all of these hold:
//!
//! - It opens. The reader refuses a bad magic, another format version, a table
//!   that does not ascend, an overlap, a payload outside the data region and a
//!   name that is not ASCII, so this module reports that refusal and does not
//!   repeat it.
//! - Every Asset Ref inside every payload resolves to a Member of the Bundle, and
//!   the Asset Type Id of the ref is the Asset Type Id of that Member.
//! - Every Root Asset that the Bundle Config declares is present, at the Asset Id
//!   that the config now implies. A Root Asset computes that id from its source
//!   and its canonical Processor Settings, so a settings edit that no cook
//!   followed is a defect, and no Bundle Record is involved.
//! - A Root Asset reaches every Member, through the two kinds of edge that a
//!   payload holds: the Models of a Model Collection Asset, and the Images of the
//!   texture slots of a Model Asset.
//!
//! Freshness is no Bundle Defect. A Debug Bundle keeps a Bundle Record that holds
//! the Read Set of every Member, so a validation of it reports the Members whose
//! Read Set no longer hashes as the record says. A Release Bundle keeps no
//! record, so its validation reports that it checked no source.
//!
//! The checks read the Bundle and the Bundle Config, and they write nothing: a
//! defect is a value of the report and never a failure of the call.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    sync::Arc,
};

use assets::file::{DecodeError, EXTENSION as ASSET_EXTENSION};
use assets::{
    Asset, AssetId, AssetRef, Bundle, BundleError, BundleForm, BundleMember, ModelAsset,
    ModelCollectionAsset,
};
use uuid::Uuid;
use vfs::{Vfs, VfsPath};

use crate::bundle::{BundleConfig, ConfigError, RootAsset};
use crate::cook::{CookMode, Header, Record};
use crate::processor::ProcessorRegistry;

/// The checks that tell whether a Bundle is sound and whether its Members are
/// current.
///
/// The value borrows the VFS that holds the Bundle Config and the Output Tree,
/// and the Processor Registry that resolves the settings of a Root Asset. It
/// holds no state, so one value validates every Bundle of a project.
#[derive(Debug, Clone, Copy)]
pub struct Validator<'a> {
    /// The virtual file system that holds the config and the Bundle.
    vfs: &'a Arc<Vfs>,
    /// The Processor Registry that resolves the Root Assets of the config.
    registry: &'a ProcessorRegistry,
}

impl<'a> Validator<'a> {
    /// Returns a validator that reads `vfs` and resolves Root Assets with
    /// `registry`.
    pub fn new(vfs: &'a Arc<Vfs>, registry: &'a ProcessorRegistry) -> Self {
        Self { vfs, registry }
    }

    /// Returns what the validation of the Bundle at `path` found, against the
    /// Bundle Config `config`, in the Bundle Form `form`.
    ///
    /// The Bundle and its config are both facts of the project, so a caller that
    /// holds one holds the other: the Bundle of a config mirrors the path of that
    /// config below the Output Tree. A form that does not lie at `path`, and a
    /// config that does not read, are defects of the report and not failures of
    /// this call, so one broken Bundle still reports every other Bundle that the
    /// caller validates.
    pub fn validate(&self, config: &VfsPath, path: &VfsPath, form: BundleForm) -> Report {
        let mut report = Report {
            path: path.clone(),
            form: None,
            members: 0,
            stored: 0,
            uncompressed: 0,
            defects: Vec::new(),
            freshness: Freshness::NotChecked,
        };

        let bundle = match self.open(path, form) {
            Ok(bundle) => bundle,
            Err(reason) => {
                report.defects.push(Defect::Open { reason });
                return report;
            }
        };
        let members = bundle.members();
        report.form = Some(bundle.form());
        report.members = members.len();
        report.stored = members
            .iter()
            .map(|member| member.storage().stored_size())
            .sum();
        report.uncompressed = members
            .iter()
            .map(|member| member.storage().uncompressed_size())
            .sum();

        let held: BTreeMap<AssetId, &BundleMember> =
            members.iter().map(|member| (member.id(), member)).collect();
        let declared = match BundleConfig::load(self.vfs, config)
            .and_then(|config| config.roots(self.registry))
        {
            Ok(roots) => roots,
            Err(reason) => {
                report.defects.push(Defect::Config {
                    path: config.clone(),
                    reason,
                });
                Vec::new()
            }
        };

        let edges = references(&bundle, &members, &held, &mut report.defects);
        roots(&declared, &held, &mut report.defects);
        unreachable(&declared, &edges, &members, &mut report.defects);
        report.freshness = self.freshness(path, form, &members);
        report
    }

    /// Returns the Bundle at `path` in the form `form`.
    ///
    /// # Errors
    ///
    /// Returns the reason that the form does not open, which is the reason that
    /// the Bundle is not sound.
    fn open(&self, path: &VfsPath, form: BundleForm) -> Result<Bundle, BundleError> {
        match form {
            BundleForm::File => Bundle::open_file(self.vfs, path),
            BundleForm::Debug => Bundle::open_debug(self.vfs, path),
        }
    }

    /// Returns whether the Members of `members` are current, as the Bundle Record
    /// of the Debug Bundle at `path` holds them.
    ///
    /// A Bundle file keeps no record, so a validation of it reports that it
    /// checked no source. A Debug Bundle that holds no record answers the same,
    /// because a record that does not open vouches for no Member.
    fn freshness(&self, path: &VfsPath, form: BundleForm, members: &[BundleMember]) -> Freshness {
        if form != BundleForm::Debug {
            return Freshness::NotChecked;
        }
        let Some(directory) = debug_directory(path) else {
            return Freshness::NotChecked;
        };
        let Some(record) = Record::open(self.vfs, &directory, Header::of(CookMode::Debug)) else {
            return Freshness::NotChecked;
        };
        Freshness::Checked {
            stale: members
                .iter()
                .filter(|member| !record.current(member.id()))
                .map(Member::of)
                .collect(),
        }
    }
}

/// What the validation of one Bundle found.
#[derive(Debug)]
pub struct Report {
    /// The path of the Bundle that the validation read.
    pub path: VfsPath,
    /// The form of the Bundle that the checks read, or `None` when the Bundle did
    /// not open.
    pub form: Option<BundleForm>,
    /// The count of the Members that the Bundle holds, and 0 when it did not open.
    pub members: usize,
    /// The stored bytes of the Bundle, and 0 when it did not open.
    pub stored: u64,
    /// The uncompressed bytes of the Bundle, and 0 when it did not open.
    pub uncompressed: u64,
    /// Every Bundle Defect, in the order of the Members that they concern.
    pub defects: Vec<Defect>,
    /// Whether the sources of the Members still hash as the Bundle Record says.
    pub freshness: Freshness,
}

impl Report {
    /// Returns whether the Bundle is sound, which is to say that it holds no
    /// defect.
    ///
    /// Freshness is no defect, so a Bundle whose sources changed is sound.
    #[must_use]
    pub fn sound(&self) -> bool {
        self.defects.is_empty()
    }
}

/// One reason that a Bundle is not sound.
#[derive(Debug)]
pub enum Defect {
    /// The Bundle does not open, so no other check reads it.
    Open {
        /// The reason that the reader refuses the Bundle.
        reason: BundleError,
    },
    /// The Bundle Config of the Bundle does not read, so the validation cannot
    /// tell which Root Assets the Bundle must hold.
    Config {
        /// The path of the config that does not read.
        path: VfsPath,
        /// The reason that the config does not read.
        reason: ConfigError,
    },
    /// An Asset Ref inside the payload of a Member resolves to no Member of the
    /// Bundle.
    Unresolved {
        /// The Member whose payload holds the ref.
        member: Member,
        /// The slot of that payload that holds the ref.
        slot: String,
        /// The Asset Id that the ref names.
        target: AssetId,
    },
    /// An Asset Ref names a Member of another Asset Type Id than the one that the
    /// ref names.
    Mismatch {
        /// The Member whose payload holds the ref.
        member: Member,
        /// The slot of that payload that holds the ref.
        slot: String,
        /// The Asset Id that the ref names.
        target: AssetId,
        /// The Asset Type Id that the ref names.
        named: Uuid,
        /// The Asset Type Id of the Member that holds that Asset Id.
        found: Uuid,
    },
    /// The Bundle Config declares a Root Asset that the Bundle does not hold.
    MissingRoot {
        /// The name that the config gives the Root Asset.
        name: String,
        /// The source of the Root Asset.
        source: VfsPath,
        /// The Asset Id that the config implies for the Root Asset.
        id: AssetId,
    },
    /// No Root Asset reaches a Member of the Bundle.
    Unreachable {
        /// The Member that nothing reaches.
        member: Member,
    },
}

impl fmt::Display for Defect {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open { reason } => write!(formatter, "the Bundle does not open: {reason}"),
            Self::Config { path, reason } => {
                write!(
                    formatter,
                    "the Bundle Config {path} does not read: {reason}"
                )
            }
            Self::Unresolved {
                member,
                slot,
                target,
            } => write!(
                formatter,
                "the Member {member} holds the Asset Ref {target} in the slot {slot}, and the Bundle holds no Member of that Asset Id"
            ),
            Self::Mismatch {
                member,
                slot,
                target,
                named,
                found,
            } => write!(
                formatter,
                "the Member {member} holds the Asset Ref {target} in the slot {slot} as the Asset Type Id {named}, and the Member of that Asset Id is {found}"
            ),
            Self::MissingRoot { name, source, id } => write!(
                formatter,
                "the Bundle Config names the Root Asset {name} of the source {source} at the Asset Id {id}, and the Bundle holds no Member of that Asset Id"
            ),
            Self::Unreachable { member } => {
                write!(formatter, "no Root Asset reaches the Member {member}")
            }
        }
    }
}

/// A Member of a Bundle, as a report names it: the Asset Id that names it inside
/// its Bundle, and the name that the Bundle gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    /// The Asset Id of the Member.
    pub id: AssetId,
    /// The name that reaches the Member, or `None` when it carries none.
    pub name: Option<String>,
}

impl Member {
    /// Returns the Member that the row `member` of a Bundle holds.
    fn of(member: &BundleMember) -> Self {
        Self {
            id: member.id(),
            name: member.name().map(str::to_owned),
        }
    }
}

impl fmt::Display for Member {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.name {
            Some(name) => write!(formatter, "{name} ({})", self.id),
            None => write!(formatter, "{}", self.id),
        }
    }
}

/// Whether the Members of a Bundle are current.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Freshness {
    /// The Bundle holds no Bundle Record, so the validation checked no source.
    NotChecked,
    /// The Bundle Record held the Read Set of every Member, and these Members are
    /// no longer current.
    Checked {
        /// The Members whose Read Set no longer hashes as the record says.
        stale: Vec<Member>,
    },
}

/// Reports every Asset Ref that does not resolve, and returns the Members that
/// each Member reaches.
///
/// A ref that resolves adds an edge even when its Asset Type Id disagrees with
/// the Member that it names, because the Member there is still the one that the
/// slot reaches.
///
/// A payload that does not decode holds no ref that the validation can read, so it
/// adds no edge. The reader accepts such a payload, so it is no defect of its
/// own: a Member that it leaves unreachable is reported as unreachable.
fn references(
    bundle: &Bundle,
    members: &[BundleMember],
    held: &BTreeMap<AssetId, &BundleMember>,
    defects: &mut Vec<Defect>,
) -> BTreeMap<AssetId, BTreeSet<AssetId>> {
    let mut edges: BTreeMap<AssetId, BTreeSet<AssetId>> = BTreeMap::new();
    for member in members {
        let Ok(references) = refs(bundle, member) else {
            continue;
        };
        for (slot, reference) in references {
            let target = reference.id();
            match held.get(&target) {
                None => defects.push(Defect::Unresolved {
                    member: Member::of(member),
                    slot,
                    target,
                }),
                Some(found) if found.asset_type() != reference.asset_type() => {
                    defects.push(Defect::Mismatch {
                        member: Member::of(member),
                        slot,
                        target,
                        named: reference.asset_type(),
                        found: found.asset_type(),
                    });
                    edges.entry(member.id()).or_default().insert(target);
                }
                Some(_) => {
                    edges.entry(member.id()).or_default().insert(target);
                }
            }
        }
    }
    edges
}

/// Returns the Asset Refs that the payload of `member` holds, each with the slot
/// that holds it.
///
/// Two payloads hold an Asset Ref and no other one does: a Model Collection Asset
/// names its Models, and a Model Asset names the Images of the texture slots of
/// its materials. A slot is the name of the Model in a collection, or the material
/// and the texture slot of a Model.
///
/// # Errors
///
/// Returns a [DecodeError] when the payload of a Model Collection Asset or of a
/// Model Asset does not decode.
fn refs(bundle: &Bundle, member: &BundleMember) -> Result<Vec<(String, AssetRef)>, DecodeError> {
    let id = member.id();
    if member.asset_type() == ModelCollectionAsset::TYPE {
        let collection: ModelCollectionAsset =
            bundle.load(AssetRef::new::<ModelCollectionAsset>(id))?;
        Ok(collection
            .models
            .into_iter()
            .map(|entry| (entry.name, entry.model))
            .collect())
    } else if member.asset_type() == ModelAsset::TYPE {
        let model: ModelAsset = bundle.load(AssetRef::new::<ModelAsset>(id))?;
        let mut found = Vec::new();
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
                    found.push((format!("{name}/{slot}"), reference));
                }
            }
        }
        Ok(found)
    } else {
        Ok(Vec::new())
    }
}

/// Reports every Root Asset that `held` does not hold at the Asset Id that the
/// config implies.
///
/// The Root Asset computes that id from its source and the canonical text of its
/// Processor Settings, so a config whose settings changed after the last cook
/// names an id that the Bundle cannot hold.
fn roots(roots: &[RootAsset], held: &BTreeMap<AssetId, &BundleMember>, defects: &mut Vec<Defect>) {
    for root in roots {
        if !held.contains_key(&root.id()) {
            defects.push(Defect::MissingRoot {
                name: root.name().to_owned(),
                source: root.source().clone(),
                id: root.id(),
            });
        }
    }
}

/// Reports every Member that no Root Asset reaches.
///
/// The walk starts at the Asset Id of every Root Asset that the config declares,
/// including a Root Asset that the Bundle does not hold: a Member that a missing
/// Root Asset held reaches nothing, so the report names it too.
fn unreachable(
    roots: &[RootAsset],
    edges: &BTreeMap<AssetId, BTreeSet<AssetId>>,
    members: &[BundleMember],
    defects: &mut Vec<Defect>,
) {
    let starts: BTreeSet<AssetId> = roots.iter().map(RootAsset::id).collect();
    let reached = closure(&starts, edges);
    for member in members {
        if !reached.contains(&member.id()) {
            defects.push(Defect::Unreachable {
                member: Member::of(member),
            });
        }
    }
}

/// Returns every Member that `starts` reach through `edges`.
fn closure(
    starts: &BTreeSet<AssetId>,
    edges: &BTreeMap<AssetId, BTreeSet<AssetId>>,
) -> BTreeSet<AssetId> {
    let mut reached = BTreeSet::new();
    let mut pending: Vec<AssetId> = starts.iter().copied().collect();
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

/// Returns the directory of the Debug Bundle that lies beside the Bundle at
/// `path`, or `None` when `path` is not the path of a Bundle file.
///
/// A Debug Bundle lies at the path of the Bundle of its config without the
/// extension, so the Bundle Record of a Bundle that a Debug cook wrote lies in
/// that directory.
fn debug_directory(path: &VfsPath) -> Option<VfsPath> {
    let directory = path
        .as_str()
        .strip_suffix(ASSET_EXTENSION)?
        .strip_suffix('.')?;
    VfsPath::new(directory).ok()
}
