use super::options::Target;
use crate::codebase::dependencies::graph::{DepGraph, KnownCallTargetRef, ResolvedCallSite};
use crate::codebase::rules::no_single_enqueue_in_loop::modules::{
    matches_resolved_candidate, ResolvedModules,
};
use no_mistakes_rules_queues::queue_rate_limit_error_delay::matching::{
    classify, SiteTargetClassification,
};

fn candidate_matches_target(
    graph: &DepGraph,
    target: &Target,
    candidate: crate::codebase::dependencies::graph::ResolvedCallCandidateRef<'_>,
    resolved: &ResolvedModules,
) -> bool {
    graph.candidate_matches_module_export(&target.module, &target.export, candidate)
        || resolved.files(&target.module).is_some_and(|files| {
            matches_resolved_candidate(files, &target.export, candidate.target)
        })
}

pub(super) fn classify_site_targets<'a>(
    graph: &DepGraph,
    targets: &'a [Target],
    site: &ResolvedCallSite,
    resolved: &ResolvedModules,
) -> SiteTargetClassification<'a> {
    classify(targets, site.targets(), |target, candidate| {
        candidate_matches_target(graph, target, candidate, resolved)
    })
}
pub(super) fn has_local_value_export_target(site: &ResolvedCallSite) -> bool {
    site.targets().any(|candidate| {
        matches!(
            candidate.target,
            KnownCallTargetRef::ModuleExport {
                specifier,
                repository_target: None,
                ..
            } if specifier.starts_with(['.', '/', '#'])
        )
    })
}
