//! Mount records and the mount table.

use std::{io, path::Path, sync::Arc};

use crate::{
    pack::PackageSource,
    path::{MountPoint, RelPath, VfsPath},
    source::{DirSource, Source},
};

/// The sources registered at one mount point, in registration order.
#[derive(Clone)]
pub struct Mount {
    /// The mount point.
    pub point: MountPoint,
    /// The sources at the mount point. The first source answers first.
    pub sources: Vec<Arc<dyn Source>>,
}

impl Mount {
    /// Opens a pack and mounts it at `point`.
    pub fn pack(point: &str, path: impl AsRef<Path>) -> io::Result<Self> {
        let point = MountPoint::new(point)?;
        let source = Arc::new(PackageSource::open(path)?);
        Ok(Self {
            point,
            sources: vec![source],
        })
    }

    /// Opens a physical directory and mounts it at `point`.
    pub fn dir(point: &str, path: impl AsRef<Path>) -> io::Result<Self> {
        let point = MountPoint::new(point)?;
        let source = Arc::new(DirSource::writable(path)?);
        Ok(Self {
            point,
            sources: vec![source],
        })
    }

    /// Mounts a directory that the first write creates at `point`.
    pub fn project_dir(point: &str, path: impl AsRef<Path>) -> io::Result<Self> {
        let point = MountPoint::new(point)?;
        Ok(Self {
            point,
            sources: vec![Arc::new(DirSource::deferred(path))],
        })
    }
}

impl std::fmt::Debug for Mount {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Mount")
            .field("point", &self.point)
            .field("sources", &self.sources.len())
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

#[derive(Clone, Debug, Default)]
pub(crate) struct MountTable {
    entries: Vec<Mount>,
}

impl MountTable {
    pub(crate) fn insert(&mut self, mount: Mount) {
        match self
            .entries
            .iter_mut()
            .find(|entry| entry.point == mount.point)
        {
            Some(entry) => entry.sources.extend(mount.sources),
            None => {
                self.entries.push(mount);
                self.entries
                    .sort_by_key(|entry| std::cmp::Reverse(depth(entry)));
            }
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::MemorySource;

    fn mount(point: &str) -> Mount {
        Mount {
            point: MountPoint::new(point).unwrap(),
            sources: vec![Arc::new(MemorySource::new())],
        }
    }

    #[test]
    fn covering_orders_by_depth() {
        let mut table = MountTable::default();
        table.insert(mount("/"));
        table.insert(mount("/a"));
        table.insert(mount("/a/b"));

        let path = VfsPath::new("/a/b/file").unwrap();
        let points: Vec<_> = table
            .covering(&path)
            .map(|mount| mount.point.as_str())
            .collect();
        assert_eq!(points, ["/a/b", "/a", "/"]);
    }

    #[test]
    fn covering_uses_path_components_not_prefixes() {
        let mut table = MountTable::default();
        table.insert(mount("/"));
        table.insert(mount("/res"));
        table.insert(mount("/res/deep"));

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
    fn a_second_mount_at_the_same_point_appends_its_sources() {
        let mut table = MountTable::default();
        table.insert(mount("/a"));
        table.insert(mount("/a"));

        assert_eq!(table.entries().len(), 1);
        assert_eq!(table.entries()[0].sources.len(), 2);
    }
}
