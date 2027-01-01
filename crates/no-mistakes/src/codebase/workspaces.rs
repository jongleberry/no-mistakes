use anyhow::Result;
use serde::Deserialize;
use std::path::{Path, PathBuf};

use super::workspace_resolution::{
    exports_to_entry_path, has_pattern_target, resolve_require_workspace_path,
    resolve_workspace_path, workspace_path_is_file,
};
pub use super::workspace_resolution::{IndexedWorkspaceMap, WorkspaceMap, WorkspacePackage};
use crate::codebase::ts_resolver::VisiblePathLookup;
use crate::codebase::{glob_normalize, ts_resolver::normalize_path};
use no_mistakes_invocation::RepoPath;

fn root_file(root: &Path, relative: &str) -> PathBuf {
    let repo_path = RepoPath::parse(relative).expect("static workspace manifest path");
    normalize_path(&repo_path.to_os_path(root))
}
#[cfg(not(any(test, feature = "test-support")))]
macro_rules! workspace_load_metrics {
    ($root:expr) => {};
}
#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
#[macro_use]
pub mod load_metrics_tests;
include!("workspaces/types.rs");
include!("workspaces/globs.rs");
include!("workspaces/pnpm_include.rs");
include!("workspaces/pnpm_include_load.rs");
include!("workspaces/pnpm_include_settings.rs");
include!("workspaces/pnpm_include_catalog.rs");
include!("workspaces/loading.rs");
include!("workspaces/package.rs");
pub(crate) mod edge_package_manifest;
mod manual;
pub use manual::{load_manual_workspace_from_source_store, ManualWorkspace};

#[cfg(test)]
mod tests;
