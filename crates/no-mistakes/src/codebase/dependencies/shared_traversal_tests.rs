use super::*;
use crate::codebase::testing_analysis::plan::FrameworkPreparationPlan;
use std::path::PathBuf;

/// `feature/tsconfig.json` owns `feature/` in the covering catalog only, and
/// only the root config includes the ambient `fixture:runtime` declaration.
fn scopes(plan: graph::GraphBuildPlan) -> (PathBuf, [SharedTraversalContext; 2]) {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/nested-discovery/ambient-ownership"),
    );
    let session = crate::codebase::analysis_session::AnalysisSession::disabled();
    let scopes = [false, true].map(|covering_ownership| {
        SharedTraversalContext::prepare_with_session_and_framework_plan(
            root.clone(),
            None,
            None,
            plan,
            session.clone(),
            FrameworkPreparationPlan::for_graph(plan),
            TraversalGraphOptions {
                needs_reverse_graph: false,
                covering_ownership,
            },
        )
        .unwrap()
    });
    (root, scopes)
}

fn proves_external_error(scope: &mut SharedTraversalContext, root: &std::path::Path) -> bool {
    let feature = root.join("feature/errors.ts");
    let graph = scope.canonical_graph().unwrap();
    let class = graph
        .class_declarations()
        .iter()
        .find(|class| class.file == feature && class.scope == "FeatureError")
        .unwrap()
        .node();
    graph
        .deps_of(&[class], None, None)
        .iter()
        .any(|entry| entry.via.contains(&EdgeKind::Extends))
}

#[test]
fn extends_graphs_are_not_shared_across_different_config_owners() {
    let (root, [mut legacy, mut covering]) = scopes(graph::GraphBuildPlan {
        imports: true,
        calls: true,
        extends: true,
        ..Default::default()
    });
    covering.share_graph_cache_if_equivalent(&legacy);

    assert_ne!(
        legacy.graph_cache_identity(),
        covering.graph_cache_identity()
    );
    assert!(proves_external_error(&mut legacy, &root));
    assert!(!proves_external_error(&mut covering, &root));
}

#[test]
fn graphs_without_extends_stay_shared_across_different_config_owners() {
    for calls in [false, true] {
        let (_, [mut legacy, mut covering]) = scopes(graph::GraphBuildPlan {
            calls,
            ..graph::GraphBuildPlan::all()
        });
        covering.share_graph_cache_if_equivalent(&legacy);

        let first = legacy.canonical_graph().unwrap();
        let second = covering.canonical_graph().unwrap();
        assert!(std::sync::Arc::ptr_eq(&first, &second), "calls: {calls}");
        assert_eq!(covering.graph_build_count(), 1, "calls: {calls}");
    }
}
