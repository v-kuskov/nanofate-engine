// SPDX-License-Identifier: GPL-3.0-or-later

mod common;

use std::{fs, io};

use bytes::Bytes;
use common::kind;
use directories::ProjectDirs;
use vfs::{Vfs, VfsPath};

const COMPANY: &str = "vfs-tests";

/// The data and cache directories of one test. Removes them from the user profile on drop.
struct Profile {
    dirs: ProjectDirs,
}

impl Profile {
    fn new(game: &str) -> Self {
        Self {
            dirs: ProjectDirs::from("", COMPANY, game).expect("the user has a home directory"),
        }
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        for dir in [self.dirs.data_dir(), self.dirs.cache_dir()] {
            let _ = fs::remove_dir_all(dir);
            if let Some(project) = dir.parent() {
                let _ = fs::remove_dir(project);
            }
        }
    }
}

#[test]
fn the_builder_serves_the_user_and_cache_directories() {
    let vfs = Vfs::builder(COMPANY, "endpoints").unwrap().build();

    let entries: Vec<_> = vfs
        .read_dir(&VfsPath::new("/").unwrap())
        .unwrap()
        .into_iter()
        .map(|entry| (entry.name, entry.is_dir))
        .collect();
    assert_eq!(
        entries,
        [("cache".to_owned(), true), ("user".to_owned(), true)],
        "the builder registers no other mount point"
    );
    assert_eq!(
        kind(vfs.load(&VfsPath::new("/assets/pack.pak").unwrap())),
        io::ErrorKind::NotFound,
        "the caller mounts the assets"
    );
}

#[test]
fn a_default_endpoint_directory_appears_on_the_first_write() {
    let profile = Profile::new("endpoints-write");
    let vfs = Vfs::builder(COMPANY, "endpoints-write").unwrap().build();

    assert!(!profile.dirs.data_dir().exists());
    assert!(!profile.dirs.cache_dir().exists());
    assert_eq!(
        kind(vfs.read_dir(&VfsPath::new("/user").unwrap())),
        io::ErrorKind::NotFound,
        "a never-written endpoint is not a directory yet"
    );
    assert_eq!(
        kind(vfs.load(&VfsPath::new("/cache/index.bin").unwrap())),
        io::ErrorKind::NotFound
    );

    let settings = VfsPath::new("/user/settings.toml").unwrap();
    let index = VfsPath::new("/cache/index.bin").unwrap();
    vfs.save(&settings, b"settings").unwrap();
    vfs.save(&index, b"index").unwrap();

    assert_eq!(
        fs::read(profile.dirs.data_dir().join("settings.toml")).unwrap(),
        b"settings"
    );
    assert_eq!(
        fs::read(profile.dirs.cache_dir().join("index.bin")).unwrap(),
        b"index"
    );
    assert_eq!(
        vfs.load(&settings).unwrap(),
        Bytes::from_static(b"settings")
    );
}
