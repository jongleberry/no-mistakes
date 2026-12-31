use super::super::{DepGraph, GraphBuildPlan, KnownCallTargetRef, ResolvedCallSite};
use super::sites_in_caller;
use std::path::{Path, PathBuf};

pub(super) fn native_plan() -> GraphBuildPlan {
    GraphBuildPlan {
        native_calls: true,
        ..Default::default()
    }
}

pub(super) fn candidate_functions(site: &ResolvedCallSite) -> Vec<(PathBuf, String)> {
    let mut found: Vec<_> = site
        .targets()
        .filter_map(|candidate| match candidate.target {
            KnownCallTargetRef::RepositoryFunction { file, scope } => Some((file, scope)),
            KnownCallTargetRef::ModuleExport {
                repository_target, ..
            } => repository_target,
            KnownCallTargetRef::Global { .. } => None,
        })
        .map(|(file, scope)| (file.to_path_buf(), scope.to_string()))
        .collect();
    found.sort();
    found
}

pub(super) fn call_site<'a>(
    graph: &'a DepGraph,
    file: &Path,
    caller: &str,
    source_callee: &str,
) -> &'a ResolvedCallSite {
    sites_in_caller(graph, file, caller)
        .into_iter()
        .find(|s| s.source_callee == std::sync::Arc::from(source_callee))
        .unwrap_or_else(|| panic!("no call of `{source_callee}` in `{caller}`"))
}
