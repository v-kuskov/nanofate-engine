// SPDX-License-Identifier: GPL-3.0-or-later

//! The source frame, converted to the Z-up frame.

/// Converts a point from the source frame to the Z-up frame by `[x, y, z] -> [x, -z, y]`.
#[must_use]
pub fn point(value: [f32; 3]) -> [f32; 3] {
    [value[0], -value[2], value[1]]
}

/// Converts a direction from the source frame to the Z-up frame by `[x, y, z] -> [x, -z, y]`.
///
/// A direction carries no position, so it takes the rule of [`point`].
#[must_use]
pub fn vector(value: [f32; 3]) -> [f32; 3] {
    point(value)
}

/// Converts a scale from the source frame to the Z-up frame by `[x, y, z] -> [x, z, y]`.
///
/// A scale names one factor per axis, so each factor follows its axis instead of
/// turning with it.
#[must_use]
pub fn scale(value: [f32; 3]) -> [f32; 3] {
    [value[0], value[2], value[1]]
}

/// Converts a rotation from the source frame to the Z-up frame, as an XYZW quaternion.
///
/// The frame change is the rotation `r` by 90 degrees about X, so a source rotation
/// `q` becomes `r * q * r^-1`. Conjugation rotates the vector part of `q` and leaves
/// `w`, and `r` rotates a vector by the rule of [`point`], so `[x, y, z, w]` becomes
/// `[x, -z, y, w]`.
#[must_use]
pub fn quaternion(value: [f32; 4]) -> [f32; 4] {
    let [x, y, z, w] = value;
    let [x, y, z] = point([x, y, z]);
    [x, y, z, w]
}

/// Converts a column-major matrix from the source frame to the Z-up frame.
///
/// A matrix becomes `r * M * r^-1` for the frame rotation `r`, so every column is
/// converted as a [`quaternion`], then the third column is negated and columns one
/// and two are swapped.
#[must_use]
pub fn matrix(value: [[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let rotated = value.map(quaternion);
    let negated = rotated[2].map(|value| -value);
    [rotated[0], negated, rotated[1], rotated[3]]
}
