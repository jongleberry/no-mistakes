use super::{admit_targets, ClosureFiles, ClosureScope};
use no_mistakes_core::codebase::dependencies::extract::ImportKind;
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use std::path::{Path, PathBuf};

pub(super) fn admit_injected_frontier<'a>(
    facts_for: &impl Fn(&PathBuf) -> Option<&'a TsFileFacts>,
    scope: &ClosureScope<'_>,
    files: &mut ClosureFiles,
    next: &mut Vec<PathBuf>,
) {
    // Both sides of a call can arrive in different import waves. Project
    // only after ordinary imports close, then admit new origins as usual.
    let resolve = |path: &Path, source: &str, kind| {
        let import =
            scope
                .resolver
                .classify_import(source, path, scope.workspace, scope.lookup, kind);
        import
            .resolver_path()
            .or_else(|| import.workspace_path())
            .and_then(|target| scope.lookup.visible_path(target))
            .map(Path::to_owned)
    };
    let injected = no_mistakes_core::codebase::dependencies::graph::injected_dependencies(
        files
            .paths
            .iter()
            .filter_map(|path| Some((path.as_path(), facts_for(path)?))),
        resolve,
        |path, source| resolve(path, source, ImportKind::Require),
    );
    admit_targets(
        injected.into_iter().map(|(_, target)| target),
        scope,
        files,
        next,
    );
}
