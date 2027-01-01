pub(crate) mod compact_json;
mod existing_root;
mod incomplete;
mod json_write;
pub mod output_format;
mod rayon_pool;
mod root_arguments;
pub mod traversal;

pub use compact_json::{
    encode_compact_json_value, print_compact_json, to_compact_json_string, write_compact_json,
    COMPACT_JSON_VERSION,
};
pub use existing_root::ensure_root_directory;
pub use incomplete::warn_incomplete_files;
pub use json_write::json_value;
pub use json_write::{json_pretty, json_string, print_json, yaml_string};
pub use output_format::{resolve_compact_format, resolve_format, CompactJsonFormat, Format};
pub use rayon_pool::{
    attach_jobs_pool_warning, init_rayon_threads, init_rayon_threads_if_requested,
    jobs_pool_mismatch, rayon_thread_count, JobsArg, JobsPoolWarning,
};
pub use root_arguments::{checked_root_relative_spellings, with_root_relative_spellings};
pub(crate) use root_arguments::{checked_spellings, RootKind};
pub use traversal::{edge_view, TraversableEdge};
pub(crate) use traversal::{
    prepared_edge_view, prepared_related_view, project_relationship_edge, related_edge_view,
};

use std::path::{Path, PathBuf};

/// Resolve edge traversal depth for commands that optionally start from roots.
///
/// With no roots, `None` means the full edge list. With roots and no explicit
/// depth, the default is direct edges only (`Some(1)`).
pub fn root_scoped_edge_depth<T>(roots: &[T], depth: Option<usize>) -> Option<usize> {
    if roots.is_empty() {
        depth
    } else {
        Some(depth.unwrap_or(1))
    }
}

pub fn resolve_root(root: &Path, cwd: &Path) -> PathBuf {
    if root.is_absolute() {
        root.to_path_buf()
    } else if root == Path::new(".") {
        cwd.to_path_buf()
    } else {
        cwd.join(root)
    }
}

pub fn resolve_optional_root(root: Option<&Path>, cwd: &Path) -> PathBuf {
    root.map(|root| resolve_root(root, cwd))
        .unwrap_or_else(|| cwd.to_path_buf())
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
