//! Mount records and the ordered mount table.

use std::{cmp::Ordering, path::Path, sync::Arc};

use crate::{
    error::VfsError,
    pack::PackageSource,
    path::{MountPoint, RelPath, VfsPath},
    source::{DirSource, Source},
};

/// One source mounted at a virtual path.
#[derive(Clone)]
pub struct Mount {
    /// The mount point.
    pub point: MountPoint,
    /// The source.
    pub source: Arc<dyn Source>,
    /// The mount priority. A higher value wins.
    pub priority: u8,
    /// Whether writes are allowed through this mount.
    pub writable: bool,
}

impl Mount {
    /// Opens a pack and mounts it at `point`.
    pub fn pack(point: &str, path: impl AsRef<Path>, priority: u8) -> Result<Self, VfsError> {
        let point = MountPoint::new(point)?;
        let source = Arc::new(PackageSource::open(path)?);
        Ok(Self {
            point,
            source,
            priority,
            writable: false,
        })
    }

    /// Opens a physical directory and mounts it at `point`.
    pub fn dir(point: &str, path: impl AsRef<Path>, priority: u8) -> Result<Self, VfsError> {
        let point = MountPoint::new(point)?;
        let source = Arc::new(DirSource::new(path)?);
        Ok(Self {
            point,
            source,
            priority,
            writable: false,
        })
    }

    /// Mounts a directory that the first write creates at `point`.
    pub fn project_dir(
        point: &str,
        path: impl AsRef<Path>,
        priority: u8,
    ) -> Result<Self, VfsError> {
        let point = MountPoint::new(point)?;
        Ok(Self {
            point,
            source: Arc::new(DirSource::deferred(path)),
            priority,
            writable: false,
        })
    }

    /// Sets the write policy for this mount.
    pub fn writable(mut self, writable: bool) -> Self {
        self.writable = writable;
        self
    }
}

impl std::fmt::Debug for Mount {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Mount")
            .field("point", &self.point)
            .field("priority", &self.priority)
            .field("writable", &self.writable)
            .finish_non_exhaustive()
    }
}

/// Returns the part of `path` below `point`, if `point` covers `path`.
pub(crate) fn rel_path<'a>(point: &MountPoint, path: &'a VfsPath) -> Option<RelPath<'a>> {
    let point = point.as_str();
    if point == "/" {
        return RelPath::new(&path[1..]).ok();
    }

    if path.as_str() == point {
        return RelPath::new("").ok();
    }

    path.as_str()
        .strip_prefix(point)
        .and_then(|rest| rest.strip_prefix('/'))
        .and_then(|rest| RelPath::new(rest).ok())
}

#[derive(Clone, Default)]
pub(crate) struct MountTable {
    entries: Vec<Mount>,
}

impl MountTable {
    pub(crate) fn insert(&mut self, mount: Mount) -> Result<(), VfsError> {
        if mount.writable && !mount.source.is_writable() {
            return Err(VfsError::Config(format!(
                "mount {} is writable but its source is read-only",
                mount.point
            )));
        }

        if self
            .entries
            .iter()
            .any(|entry| entry.point == mount.point && entry.priority == mount.priority)
        {
            return Err(VfsError::AlreadyExists);
        }

        self.entries.push(mount);
        self.entries.sort_by(compare_mounts);
        Ok(())
    }

    pub(crate) fn remove(&mut self, point: &MountPoint, priority: u8) -> Result<(), VfsError> {
        let Some(index) = self
            .entries
            .iter()
            .position(|entry| entry.point == *point && entry.priority == priority)
        else {
            return Err(VfsError::NotFound);
        };

        self.entries.remove(index);
        Ok(())
    }

    pub(crate) fn covering<'a>(&'a self, path: &'a VfsPath) -> impl Iterator<Item = &'a Mount> {
        self.entries.iter().filter(move |mount| covers(mount, path))
    }

    pub(crate) fn entries(&self) -> &[Mount] {
        &self.entries
    }
}

fn depth(mount: &Mount) -> usize {
    if mount.point.as_str() == "/" {
        0
    } else {
        mount.point.as_str().matches('/').count()
    }
}

fn covers(mount: &Mount, path: &VfsPath) -> bool {
    let point = mount.point.as_str();
    point == "/"
        || path.as_str() == point
        || path
            .as_str()
            .strip_prefix(point)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn compare_mounts(left: &Mount, right: &Mount) -> Ordering {
    depth(right)
        .cmp(&depth(left))
        .then_with(|| right.priority.cmp(&left.priority))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::MemorySource;

    fn mount(point: &str, priority: u8) -> Mount {
        Mount {
            point: MountPoint::new(point).unwrap(),
            source: Arc::new(MemorySource::new()),
            priority,
            writable: false,
        }
    }

    #[test]
    fn covering_orders_by_depth_then_priority() {
        let mut table = MountTable::default();
        table.insert(mount("/", 0)).unwrap();
        table.insert(mount("/a", 0)).unwrap();
        table.insert(mount("/a/b", 1)).unwrap();
        table.insert(mount("/a", 2)).unwrap();

        let path = VfsPath::new("/a/b/file").unwrap();
        let points: Vec<_> = table
            .covering(&path)
            .map(|mount| (mount.point.as_str(), mount.priority))
            .collect();
        assert_eq!(points, [("/a/b", 1), ("/a", 2), ("/a", 0), ("/", 0)]);
    }

    #[test]
    fn covering_uses_path_components_not_prefixes() {
        let mut table = MountTable::default();
        table.insert(mount("/", 0)).unwrap();
        table.insert(mount("/res", 0)).unwrap();
        table.insert(mount("/res/deep", 0)).unwrap();

        let path = VfsPath::new("/res/deep/file").unwrap();
        let points: Vec<_> = table
            .covering(&path)
            .map(|mount| mount.point.as_str())
            .collect();
        assert_eq!(points, ["/res/deep", "/res", "/"]);

        let path = VfsPath::new("/resource").unwrap();
        let points: Vec<_> = table
            .covering(&path)
            .map(|mount| mount.point.as_str())
            .collect();
        assert_eq!(points, ["/"]);
    }

    #[test]
    fn rel_path_strips_the_mount_point() {
        let root = MountPoint::new("/").unwrap();
        assert_eq!(
            rel_path(&root, &VfsPath::new("/").unwrap()),
            Some(RelPath::new("").unwrap())
        );
        assert_eq!(
            rel_path(&root, &VfsPath::new("/x").unwrap()),
            Some(RelPath::new("x").unwrap())
        );

        let a = MountPoint::new("/a").unwrap();
        assert_eq!(
            rel_path(&a, &VfsPath::new("/a").unwrap()),
            Some(RelPath::new("").unwrap())
        );
        assert_eq!(
            rel_path(&a, &VfsPath::new("/a/b").unwrap()),
            Some(RelPath::new("b").unwrap())
        );
        assert_eq!(rel_path(&a, &VfsPath::new("/ab").unwrap()), None);
    }

    #[test]
    fn insert_and_remove_report_missing_or_duplicate_mounts() {
        let mut table = MountTable::default();
        table.insert(mount("/a", 0)).unwrap();
        assert!(matches!(
            table.insert(mount("/a", 0)),
            Err(VfsError::AlreadyExists)
        ));

        let point = MountPoint::new("/a").unwrap();
        table.remove(&point, 0).unwrap();
        assert!(matches!(table.remove(&point, 0), Err(VfsError::NotFound)));
    }
}
