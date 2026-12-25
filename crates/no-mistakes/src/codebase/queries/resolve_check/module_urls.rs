use super::ignored::may_be_ignored_file;
use super::{ImportRow, Status};
use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::ts_resolver::{emitted_module_paths, VisiblePathLookup};
use crate::codebase::ts_resources::{ResourceCall, ResourceCallKind};
use std::path::{Path, PathBuf};

/// Rows for `new URL("./file", import.meta.url)`. A URL that names a directory
/// gets no row.
///
/// Only a worker constructor proves that the file is loaded. Any other URL can
/// name a file that the code writes or a build creates, so a missing target is
/// `unknown` and does not fail the check. So is a path without `./` or `../`, which
/// a bundler can resolve in ways that this check does not see, such as a file of an
/// installed package.
pub(super) fn module_url_rows(
    calls: &[ResourceCall],
    importing_file: &Path,
    root: &Path,
    visible: &dyn VisiblePathLookup,
    candidates: impl Fn(&ResourceCall) -> Vec<PathBuf>,
) -> Vec<ImportRow> {
    calls
        .iter()
        .filter_map(|call| {
            let path = call.module_url_path(importing_file)?;
            let target = candidates(call)
                .iter()
                .flat_map(|path| emitted_module_paths(path))
                .find(|candidate| visible.contains_visible(candidate));
            let status = match &target {
                Some(_) => Status::Resolved,
                None if path.is_dir() => return None,
                None if call.kind == ResourceCallKind::WorkerUrl
                    && call.names_relative_path()
                    && is_missing(&path) =>
                {
                    Status::Unresolved
                }
                None => Status::Unknown,
            };
            let candidates = if status == Status::Unresolved {
                emitted_module_paths(&path)
                    .into_iter()
                    .filter(|candidate| may_be_ignored_file(candidate, root, visible))
                    .collect()
            } else {
                Vec::new()
            };
            Some(ImportRow {
                specifier: call.path.value.clone(),
                kind: "url",
                status,
                resolved: target.map(|target| super::super::shared::rel_str(&target, root)),
                computed: false,
                ignored_by: None,
                candidates,
            })
        })
        .collect()
}

/// Bundlers also accept a worker path without its script extension, and an
/// ignored build output exists although it is not part of the project.
fn is_missing(path: &Path) -> bool {
    is_indexable(path) && !path.exists()
}
