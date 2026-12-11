// SPDX-License-Identifier: GPL-3.0-or-later

use assets_pipeline::cook::{AssetPathError, mirrored_path};
use vfs::VfsPath;

/// A config that lies outside the config root gives no Bundle path, so the
/// caller reads one refusal instead of a Bundle that mirrors nothing.
#[test]
fn a_config_outside_the_config_root_is_refused() {
    let config_root = VfsPath::new("/bundles").expect("the path holds");
    let output_root = VfsPath::new("/assets").expect("the path holds");
    let config = VfsPath::new("/elsewhere/hero.toml").expect("the path holds");

    let error = mirrored_path(&config_root, &output_root, &config)
        .expect_err("the config lies outside the config root");

    assert!(
        matches!(&error, AssetPathError::Outside { file, root } if file == &config && root == &config_root),
        "{error:?}"
    );
}
