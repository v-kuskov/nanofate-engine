// SPDX-License-Identifier: GPL-3.0-or-later

//! The Asset Script: the Lua 5.5 script that declares the Bundles of a project.
//!
//! The script runs once in a fresh Lua state with the current directory at the
//! project root. It receives the global `Cook` table, which names the processors
//! of the Processor Registry, the global `mount` function, which records one
//! Mount declaration, the global `build` function, which records one Bundle and
//! its Root Declarations, and the global `DEBUG`, which is true under a Debug
//! cook and false under a Release cook. The script records data and the state
//! drops before the declarations resolve against the VFS and the registry.

use std::{cell::RefCell, path::Path, rc::Rc, sync::Arc};

use mlua::{Lua, Table, Value};
use vfs::{Vfs, VfsPath};

use crate::{cook::CookMode, processor::ProcessorRegistry};

mod declaration;
mod error;
mod plan;

use declaration::{
    RawBundle, RawMount, RawScript, extract_bundle, extract_mount, resolve, resolve_mounts,
};
pub use error::{
    BundleNameError, DeclarationError, RepeatedAssetIds, RepeatedRootNames, ScriptError,
};
pub use plan::{BundleName, PreparedScript, ScriptBundle, ScriptPlan};

/// The name of the Asset Script at the project root.
pub const ASSET_SCRIPT: &str = "assets.lua";

/// The directory of Build Scripts, below the project root.
pub const BUILD_SCRIPTS: &str = "build-scripts";

/// Runs the Asset Script at `script`, resolves its Mount declarations through
/// the VFS, and resolves every Root Declaration against `registry`.
///
/// The script runs in a fresh Lua 5.5 state, and its `DEBUG` global is true
/// under a Debug cook, so the script and its Build Scripts choose the Processor
/// Settings that the Cook Mode asks for. The state drops after the script
/// declares its Mounts and Bundles, before the declarations resolve. The Build
/// Scripts are reached through `require` from below the physical project root,
/// and a relative Mount path resolves against that root.
///
/// The result holds the plan and the VFS that `vfs` gives with every Mount of
/// the script applied.
///
/// # Errors
///
/// Returns a [ScriptError] when the script does not read, does not execute,
/// rejects a Mount declaration, declares a Bundle more than once, rejects a Root
/// Declaration, repeats a Root Asset name, gives two Root Assets of one Bundle
/// one Asset Id, or runs over a project root that has no physical directory.
pub fn execute(
    vfs: Arc<Vfs>,
    script: &VfsPath,
    registry: &ProcessorRegistry,
    mode: CookMode,
) -> Result<PreparedScript, ScriptError> {
    let bytes = vfs.load(script).map_err(|source| ScriptError::Read {
        script: script.clone(),
        source,
    })?;
    let text = String::from_utf8(bytes.to_vec()).map_err(|source| ScriptError::Text {
        script: script.clone(),
        source,
    })?;
    let root_path = VfsPath::new("/").expect("the root is a virtual path");
    let root = vfs
        .directory(&root_path)
        .ok_or_else(|| ScriptError::ProjectRoot {
            script: script.clone(),
        })?;

    let declared = declare(script, &text, registry, mode, &root)?;
    let mounts = resolve_mounts(script, declared.mounts, &root)?;
    let bundles = resolve(script, registry, declared.bundles)?;
    let mounted = Arc::new(vfs.with_mounts(mounts));
    Ok(PreparedScript::new(ScriptPlan { bundles }, mounted))
}

/// The first declaration error that a `mount` or `build` call rejects.
#[derive(Clone)]
struct Rejection(Rc<RefCell<Option<ScriptError>>>);

impl Rejection {
    /// Returns a Rejection that records no error.
    fn new() -> Self {
        Self(Rc::new(RefCell::new(None)))
    }

    /// Records `error` when no earlier rejection recorded one, and returns the
    /// Lua error that ends the call.
    fn reject(&self, error: ScriptError) -> mlua::Error {
        let message = error.to_string();
        let mut recorded = self.0.borrow_mut();
        if recorded.is_none() {
            *recorded = Some(error);
        }
        mlua::Error::runtime(message)
    }

    /// Returns the recorded error, when a call rejected a declaration.
    fn take(&self) -> Option<ScriptError> {
        self.0.borrow_mut().take()
    }
}

/// Builds the `require` search path that reaches the Build Scripts below the
/// physical project root `root`, and appends it to the existing `current` path.
fn build_scripts_path(root: &str, current: &str) -> String {
    let root_text = root
        .strip_prefix(r"\\?\")
        .unwrap_or(root)
        .replace('\\', "/");
    let entries =
        format!("{root_text}/{BUILD_SCRIPTS}/?.lua;{root_text}/{BUILD_SCRIPTS}/?/init.lua");
    if current.is_empty() {
        entries
    } else {
        format!("{current};{entries}")
    }
}

/// Executes the script and returns the Mounts and Bundles that its `mount` and
/// `build` calls record.
fn declare(
    script: &VfsPath,
    text: &str,
    registry: &ProcessorRegistry,
    mode: CookMode,
    root: &Path,
) -> Result<RawScript, ScriptError> {
    let lua = Lua::new();
    let builds: Rc<RefCell<Vec<RawBundle>>> = Rc::new(RefCell::new(Vec::new()));
    let mounts: Rc<RefCell<Vec<RawMount>>> = Rc::new(RefCell::new(Vec::new()));
    let rejected = Rejection::new();

    let execution_error = |source: mlua::Error| ScriptError::Execute {
        script: script.to_owned(),
        source: Box::new(source),
    };

    let globals = lua.globals();
    let cook = lua.create_table().map_err(execution_error)?;
    for entry in registry.entries() {
        cook.set(entry.name(), entry.name())
            .map_err(execution_error)?;
    }
    globals.set("Cook", cook).map_err(execution_error)?;
    globals
        .set("DEBUG", mode == CookMode::Debug)
        .map_err(execution_error)?;

    let mount = {
        let mounts = Rc::clone(&mounts);
        let rejection = rejected.clone();
        let path = script.to_owned();
        lua.create_function(move |_, (point, target): (Value, Value)| {
            match extract_mount(&path, point, target) {
                Ok(declared) => {
                    mounts.borrow_mut().push(declared);
                    Ok(())
                }
                Err(error) => Err(rejection.reject(error)),
            }
        })
        .map_err(execution_error)?
    };
    globals.set("mount", mount).map_err(execution_error)?;

    let build = {
        let builds = Rc::clone(&builds);
        let rejection = rejected.clone();
        let path = script.to_owned();
        lua.create_function(move |_, (name, map): (Value, Value)| {
            match extract_bundle(&path, name, map) {
                Ok(bundle) => {
                    builds.borrow_mut().push(bundle);
                    Ok(())
                }
                Err(error) => Err(rejection.reject(error)),
            }
        })
        .map_err(execution_error)?
    };
    globals.set("build", build).map_err(execution_error)?;

    let package: Table = globals.get("package").map_err(execution_error)?;
    let current: String = package.get("path").map_err(execution_error)?;
    let root_text = root.to_string_lossy();
    let path = build_scripts_path(&root_text, &current);
    package.set("path", path).map_err(execution_error)?;

    let outcome = lua
        .load(text)
        .set_name(format!("@{}", script.as_str()))
        .exec();
    drop(lua);

    if let Some(error) = rejected.take() {
        return Err(error);
    }
    match outcome {
        Ok(()) => Ok(RawScript {
            mounts: mounts.borrow_mut().split_off(0),
            bundles: builds.borrow_mut().split_off(0),
        }),
        Err(source) => Err(ScriptError::Execute {
            script: script.to_owned(),
            source: Box::new(source),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::build_scripts_path;

    #[test]
    fn build_scripts_path_appends_to_a_forward_slash_path() {
        assert_eq!(
            build_scripts_path("/project", "/lua/?.lua"),
            "/lua/?.lua;/project/build-scripts/?.lua;/project/build-scripts/?/init.lua"
        );
    }

    #[test]
    fn build_scripts_path_strips_a_windows_prefix_and_rewrites_separators() {
        assert_eq!(
            build_scripts_path(r"\\?\C:\project", ""),
            "C:/project/build-scripts/?.lua;C:/project/build-scripts/?/init.lua"
        );
    }
}
