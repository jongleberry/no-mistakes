use super::{ImportRow, Status};
use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::ts_resolver::{emitted_module_paths, normalize_path, VisiblePathLookup};
use crate::codebase::ts_resources::{ResourceCall, ResourceCallKind};
use std::path::Path;

/// Rows for `new URL("./file", import.meta.url)`. A URL that names a directory
/// gets no row.
///
/// Only a worker constructor proves that the file is loaded. Any other URL can
/// name a file that the code writes or a build creates, so a missing target is
/// `unknown` and does not fail the check.
pub(super) fn module_url_rows(
    calls: &[ResourceCall],
    importing_file: &Path,
    root: &Path,
    visible: &dyn VisiblePathLookup,
) -> Vec<ImportRow> {
    let directory = importing_file.parent().unwrap_or(root);
    calls
        .iter()
        .filter(|call| {
            matches!(
                call.kind,
                ResourceCallKind::ModuleUrl | ResourceCallKind::WorkerUrl
            )
        })
        .filter_map(|call| {
            let path = normalize_path(&directory.join(&call.path.value));
            let target = emitted_module_paths(&path)
                .into_iter()
                .find(|candidate| visible.contains_visible(candidate));
            let status = match &target {
                Some(_) => Status::Resolved,
                None if path.is_dir() => return None,
                None if call.kind == ResourceCallKind::WorkerUrl && is_missing(&path) => {
                    Status::Unresolved
                }
                None => Status::Unknown,
            };
            Some(ImportRow {
                specifier: call.path.value.clone(),
                kind: "url",
                status,
                resolved: target.map(|target| super::super::shared::rel_str(&target, root)),
                computed: false,
            })
        })
        .collect()
}

/// Bundlers also accept a worker path without its script extension, and an
/// ignored build output exists although it is not part of the project.
fn is_missing(path: &Path) -> bool {
    is_indexable(path) && !path.exists()
}
