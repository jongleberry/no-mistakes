use super::ts_resolver::{normalize_path, VisiblePathLookup};
use std::cmp::Ordering;
use std::path::{Path, PathBuf};

include!("workspace_resolution/models.rs");
include!("workspace_resolution/indexed.rs");
include!("workspace_resolution/type_versions.rs");
include!("workspace_resolution/version_gaps.rs");
include!("workspace_resolution/conditions.rs");
include!("workspace_resolution/vitest.rs");
include!("workspace_resolution/projection_key.rs");
include!("workspace_resolution/typescript_package.rs");
include!("workspace_resolution/package_model.rs");
include!("workspace_resolution/exports.rs");
include!("workspace_resolution/path.rs");
include!("workspace_resolution/indexed_root.rs");
include!("workspace_resolution/indexed_candidates.rs");
include!("workspace_resolution/indexed_prefix_candidates.rs");
include!("workspace_resolution/indexed_created_require.rs");
include!("workspace_resolution/indexed_package_types.rs");
include!("workspace_resolution/indexed_linked_dirs.rs");

#[doc(hidden)]
pub mod test_helpers;

#[cfg(test)]
mod exports_strict_tests;
#[cfg(test)]
mod indexed_created_require_tests;
#[cfg(test)]
mod indexed_package_types_tests;
#[cfg(test)]
mod indexed_prefix_candidates_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod typescript_fallthrough_tests;
#[cfg(test)]
mod typescript_package_tests;
#[cfg(test)]
mod unbuilt_target_tests;
