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
            let resolved = target.map(|target| super::super::shared::rel_str(&target, root));
            Some(ImportRow {
                specifier: call.path.value.clone(),
                kind: "url",
                status,
                runtime_target: resolved.clone(),
                resolved,
                compiler_target: None,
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

/// Rows for `import.meta.glob` alias patterns or bases that no tsconfig path
/// names. A resolvable alias glob is an ordinary import and gets no row.
pub(super) fn unresolved_glob_alias_rows(
    globs: &[no_mistakes_ts_facts::extract::ImportMetaGlob],
    resolver: &crate::codebase::ts_resolver::ImportResolver,
) -> Vec<ImportRow> {
    // The visitor reaches a call twice, so one call's inputs can repeat in
    // order (`a, b, a, b`); deduplicate by `(line, input)` while keeping order.
    let mut seen = crate::fx::fx_set();
    globs
        .iter()
        .flat_map(|glob| {
            glob.alias_inputs
                .iter()
                .map(move |input| (glob.line, input))
        })
        .filter(|(_, input)| !resolver.matches_alias(input.strip_prefix('!').unwrap_or(input)))
        .filter(|(line, input)| seen.insert((*line, input.as_str())))
        .map(|(_, input)| ImportRow {
            specifier: input.clone(),
            kind: super::classification::kind_str(
                crate::codebase::dependencies::extract::ImportKind::Dynamic,
            ),
            status: Status::Unresolved,
            resolved: None,
            compiler_target: None,
            runtime_target: None,
            computed: true,
            ignored_by: None,
            candidates: Vec::new(),
        })
        .collect()
}

#[cfg(test)]
#[path = "module_urls_tests.rs"]
mod module_urls_tests;
