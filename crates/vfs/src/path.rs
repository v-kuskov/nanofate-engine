// SPDX-License-Identifier: GPL-3.0-or-later

//! Virtual path types and their validation rules.

use core::{fmt, ops::Deref};
use std::io;

use speedy::{Context, Readable, Reader, Writable, Writer};
use thiserror::Error;

/// The maximum accepted virtual path length in bytes.
pub const MAX_PATH: usize = 1024;

/// A reason a path is not valid.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PathError {
    /// The path is not absolute.
    #[error("path is not absolute")]
    NotAbsolute,
    /// The path is longer than [`MAX_PATH`].
    #[error("path is longer than {MAX_PATH} bytes")]
    TooLong,
    /// The path contains a byte outside the allowed set.
    #[error("path contains an invalid byte")]
    InvalidByte,
    /// The path contains an empty component.
    #[error("path contains an empty component")]
    EmptyComponent,
    /// The path ends with a separator.
    #[error("path ends with a separator")]
    TrailingSeparator,
    /// The path contains a `.` component.
    #[error("path contains a current-directory component")]
    DotComponent,
    /// The path contains a `..` component.
    #[error("path contains a parent-directory component")]
    ParentComponent,
    /// A relative path starts with a separator.
    #[error("relative path starts with a separator")]
    Absolute,
}

impl From<PathError> for io::Error {
    fn from(error: PathError) -> Self {
        io::Error::new(io::ErrorKind::InvalidInput, error)
    }
}

/// An absolute, normalized virtual path.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VfsPath(String);

impl VfsPath {
    /// Creates a path after validating it.
    pub fn new(path: impl AsRef<str>) -> Result<Self, PathError> {
        let path = path.as_ref();
        validate_absolute(path)?;
        Ok(Self(path.to_owned()))
    }

    /// Returns the path as a string slice.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl Deref for VfsPath {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl AsRef<str> for VfsPath {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for VfsPath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl<C: Context> Writable<C> for VfsPath {
    fn write_to<W: ?Sized + Writer<C>>(&self, writer: &mut W) -> Result<(), C::Error> {
        self.as_str().write_to(writer)
    }

    fn bytes_needed(&self) -> Result<usize, C::Error> {
        <str as Writable<C>>::bytes_needed(self.as_str())
    }
}

impl<'a, C: Context> Readable<'a, C> for VfsPath {
    fn read_from<R: Reader<'a, C>>(reader: &mut R) -> Result<Self, C::Error> {
        let path = String::read_from(reader)?;
        Self::new(path).map_err(|error| C::Error::from(speedy::Error::custom(error.to_string())))
    }
}

/// A validated path that can serve as a mount point.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MountPoint(VfsPath);

impl MountPoint {
    /// Creates a mount point after validating it.
    pub fn new(path: impl AsRef<str>) -> Result<Self, PathError> {
        VfsPath::new(path).map(Self)
    }

    /// Returns the mount point as a string slice.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl Deref for MountPoint {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        self.0.as_str()
    }
}

impl fmt::Display for MountPoint {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// A borrowed path relative to a mount point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RelPath<'a>(&'a str);

impl<'a> RelPath<'a> {
    /// Creates a relative path after validating it.
    pub fn new(path: &'a str) -> Result<Self, PathError> {
        validate_relative(path)?;
        Ok(Self(path))
    }

    /// Returns the relative path as a string slice.
    pub fn as_str(self) -> &'a str {
        self.0
    }

    /// Returns whether this path is the mount root.
    pub fn is_empty(self) -> bool {
        self.0.is_empty()
    }
}

impl<'a> Deref for RelPath<'a> {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        self.0
    }
}

impl<'a> fmt::Display for RelPath<'a> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0)
    }
}

pub(crate) fn ancestors(path: &str) -> impl Iterator<Item = &str> {
    path.match_indices('/')
        .map(move |(offset, _)| &path[..offset])
}

fn validate_absolute(path: &str) -> Result<(), PathError> {
    if path.len() > MAX_PATH {
        return Err(PathError::TooLong);
    }

    if !path.starts_with('/') {
        return Err(PathError::NotAbsolute);
    }

    if path == "/" {
        return Ok(());
    }

    if path.ends_with('/') {
        return Err(PathError::TrailingSeparator);
    }

    for component in path[1..].split('/') {
        validate_component(component)?;
    }

    Ok(())
}

fn validate_relative(path: &str) -> Result<(), PathError> {
    if path.len() > MAX_PATH {
        return Err(PathError::TooLong);
    }

    if path.starts_with('/') {
        return Err(PathError::Absolute);
    }

    if path.is_empty() {
        return Ok(());
    }

    if path.ends_with('/') {
        return Err(PathError::TrailingSeparator);
    }

    for component in path.split('/') {
        validate_component(component)?;
    }

    Ok(())
}

pub(crate) fn validate_component(component: &str) -> Result<(), PathError> {
    if component.is_empty() {
        return Err(PathError::EmptyComponent);
    }

    if component == "." {
        return Err(PathError::DotComponent);
    }

    if component == ".." {
        return Err(PathError::ParentComponent);
    }

    if !component.bytes().all(|byte| {
        byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'_' | b'-')
    }) {
        return Err(PathError::InvalidByte);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_paths() {
        for path in ["/", "/a", "/a/b", "/a.b_c-d/0"] {
            assert!(VfsPath::new(path).is_ok(), "{path}");
        }
    }

    #[test]
    fn rejects_invalid_paths() {
        let cases = [
            ("", PathError::NotAbsolute),
            ("a", PathError::NotAbsolute),
            ("//a", PathError::EmptyComponent),
            ("/a/", PathError::TrailingSeparator),
            ("/a//b", PathError::EmptyComponent),
            ("/a/./b", PathError::DotComponent),
            ("/a/../b", PathError::ParentComponent),
            ("/A", PathError::InvalidByte),
            ("/a b", PathError::InvalidByte),
        ];

        for (path, expected) in cases {
            assert_eq!(VfsPath::new(path).unwrap_err(), expected, "{path}");
        }
    }

    #[test]
    fn rejects_long_paths() {
        let path = format!("/{}", "a".repeat(MAX_PATH));
        assert_eq!(VfsPath::new(path).unwrap_err(), PathError::TooLong);
    }

    #[test]
    fn accepts_a_path_at_the_length_limit() {
        let path = format!("/{}", "a".repeat(MAX_PATH - 1));
        assert_eq!(path.len(), MAX_PATH);
        assert!(VfsPath::new(&path).is_ok());
    }

    #[test]
    fn paths_round_trip_and_reject_invalid_bytes() {
        use speedy::LittleEndian;

        let path = VfsPath::new("/res/a.txt").unwrap();
        let bytes = path.write_to_vec_with_ctx(LittleEndian {}).unwrap();
        let (decoded, consumed) =
            VfsPath::read_with_length_from_buffer_with_ctx(LittleEndian {}, &bytes);
        assert_eq!(decoded.unwrap(), path);
        assert_eq!(consumed, bytes.len());

        let invalid = "relative".to_owned();
        let bytes = invalid.write_to_vec_with_ctx(LittleEndian {}).unwrap();
        assert!(
            VfsPath::read_with_length_from_buffer_with_ctx(LittleEndian {}, &bytes)
                .0
                .is_err()
        );
    }

    #[test]
    fn mount_points_are_absolute_paths() {
        assert_eq!(MountPoint::new("/").unwrap().as_str(), "/");
        assert_eq!(MountPoint::new("/res").unwrap().to_string(), "/res");
        assert_eq!(MountPoint::new("res").unwrap_err(), PathError::NotAbsolute);
    }

    #[test]
    fn relative_paths_reject_every_invalid_shape() {
        let cases = [
            ("/a", PathError::Absolute),
            ("a/", PathError::TrailingSeparator),
            ("a//b", PathError::EmptyComponent),
            ("a/./b", PathError::DotComponent),
            ("a/../b", PathError::ParentComponent),
            ("A", PathError::InvalidByte),
            ("a b", PathError::InvalidByte),
        ];

        for (path, expected) in cases {
            assert_eq!(RelPath::new(path).unwrap_err(), expected, "{path}");
        }
    }

    #[test]
    fn relative_paths_have_a_length_limit() {
        let path = "a".repeat(MAX_PATH);
        assert!(RelPath::new(&path).is_ok());
        assert_eq!(
            RelPath::new(&format!("{path}a")).unwrap_err(),
            PathError::TooLong
        );
    }

    #[test]
    fn relative_paths_expose_their_string() {
        let root = RelPath::new("").unwrap();
        assert!(root.is_empty());
        assert_eq!(root.as_str(), "");
        assert_eq!(root.to_string(), "");

        let nested = RelPath::new("a/b").unwrap();
        assert!(!nested.is_empty());
        assert_eq!(nested.as_str(), "a/b");
        assert_eq!(nested.to_string(), "a/b");
    }
}
