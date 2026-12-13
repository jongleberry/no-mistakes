use super::ts_resolver::{normalize_path, VisiblePathLookup};
use std::cmp::Ordering;
use std::path::{Path, PathBuf};

include!("workspace_resolution/models.rs");
include!("workspace_resolution/indexed.rs");
include!("workspace_resolution/indexed_candidates.rs");
include!("workspace_resolution/projection_key.rs");
include!("workspace_resolution/package_model.rs");
include!("workspace_resolution/load_kind.rs");
include!("workspace_resolution/exports.rs");
include!("workspace_resolution/path.rs");

#[doc(hidden)]
pub mod test_helpers;

#[cfg(test)]
mod tests;
