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

#[derive(Clone)]
pub(crate) struct MountEntry {
    pub(crate) mount: Mount,
    order: u64,
}

impl MountEntry {
    pub(crate) fn rel<'a>(&self, path: &'a VfsPath) -> Option<RelPath<'a>> {
        let point = self.mount.point.as_str();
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

    fn depth(&self) -> usize {
        if self.mount.point.as_str() == "/" {
            0
        } else {
            self.mount.point.as_str().matches('/').count()
        }
    }

    fn covers(&self, path: &VfsPath) -> bool {
        let point = self.mount.point.as_str();
        point == "/"
            || path.as_str() == point
            || path
                .as_str()
                .strip_prefix(point)
                .is_some_and(|rest| rest.starts_with('/'))
    }
}

#[derive(Clone, Default)]
pub(crate) struct MountTable {
    entries: Vec<MountEntry>,
    next_order: u64,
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
            .any(|entry| entry.mount.point == mount.point && entry.mount.priority == mount.priority)
        {
            return Err(VfsError::AlreadyExists);
        }

        let order = self.next_order;
        self.next_order += 1;
        self.entries.push(MountEntry { mount, order });
        self.entries.sort_by(compare_entries);
        Ok(())
    }

    pub(crate) fn remove(&mut self, point: &MountPoint, priority: u8) -> Result<(), VfsError> {
        let Some(index) = self
            .entries
            .iter()
            .position(|entry| entry.mount.point == *point && entry.mount.priority == priority)
        else {
            return Err(VfsError::NotFound);
        };

        self.entries.remove(index);
        Ok(())
    }

    pub(crate) fn covering<'a>(
        &'a self,
        path: &'a VfsPath,
    ) -> impl Iterator<Item = &'a MountEntry> {
        self.entries.iter().filter(move |entry| entry.covers(path))
    }

    pub(crate) fn entries(&self) -> &[MountEntry] {
        &self.entries
    }
}

fn compare_entries(left: &MountEntry, right: &MountEntry) -> Ordering {
    right
        .depth()
        .cmp(&left.depth())
        .then_with(|| right.mount.priority.cmp(&left.mount.priority))
        .then_with(|| left.order.cmp(&right.order))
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
    fn entries_sort_by_depth_priority_and_insertion_order() {
        let mut table = MountTable::default();
        table.insert(mount("/", 0)).unwrap();
        table.insert(mount("/a", 0)).unwrap();
        table.insert(mount("/a/b", 1)).unwrap();
        table.insert(mount("/a", 2)).unwrap();

        let points: Vec<_> = table
            .entries()
            .iter()
            .map(|entry| (entry.mount.point.as_str(), entry.mount.priority))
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
            .map(|entry| entry.mount.point.as_str())
            .collect();
        assert_eq!(points, ["/res/deep", "/res", "/"]);

        let path = VfsPath::new("/resource").unwrap();
        let points: Vec<_> = table
            .covering(&path)
            .map(|entry| entry.mount.point.as_str())
            .collect();
        assert_eq!(points, ["/"]);
    }

    #[test]
    fn relative_paths_strip_the_mount_point() {
        let mut table = MountTable::default();
        table.insert(mount("/", 0)).unwrap();
        table.insert(mount("/a", 0)).unwrap();

        let root = table.entries().last().unwrap();
        assert_eq!(
            root.rel(&VfsPath::new("/").unwrap()),
            Some(RelPath::new("").unwrap())
        );
        assert_eq!(
            root.rel(&VfsPath::new("/x").unwrap()),
            Some(RelPath::new("x").unwrap())
        );

        let a = table
            .entries()
            .iter()
            .find(|entry| entry.mount.point.as_str() == "/a")
            .unwrap();
        assert_eq!(
            a.rel(&VfsPath::new("/a").unwrap()),
            Some(RelPath::new("").unwrap())
        );
        assert_eq!(
            a.rel(&VfsPath::new("/a/b").unwrap()),
            Some(RelPath::new("b").unwrap())
        );
        assert_eq!(a.rel(&VfsPath::new("/ab").unwrap()), None);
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
