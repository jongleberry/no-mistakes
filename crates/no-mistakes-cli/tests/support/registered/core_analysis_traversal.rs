use crate::codebase::dependencies::{
    collect_and_filter_entries_shared, Direction, Format, RelationshipArg, SharedTraversalContext,
    TraverseArgs, TraverseProjection,
};
use std::path::PathBuf;
use std::sync::Arc;

fn traverse_args(root: PathBuf, files: Vec<PathBuf>) -> TraverseArgs {
    TraverseArgs {
        files,
        file_symbols: Vec::new(),
        file_entrypoints_are_structured: Vec::new(),
        root: Some(root),
        tsconfig: None,
        depth: Some(3),
        filters: Vec::new(),
        target_modules: Vec::new(),
        tests: Vec::new(),
        relationships: Vec::new(),
        include_symbols: false,
        format: Some(Format::Json),
        json: false,
        candidate_include: Vec::new(),
        candidate_exclude: Vec::new(),
        projection: TraverseProjection::Graph,
        timings: false,
    }
}

#[test]
fn core_analysis_traversal_reuses_workspace_manifest_documents_across_lazy_and_symbol_paths() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/performance/core-analysis"),
    );
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let session = crate::codebase::analysis_session::AnalysisSession::new(Some(Arc::clone(
        &observer,
    )));
    let build_plan = crate::codebase::dependencies::graph::GraphBuildPlan {
        imports: true,
        symbols: true,
        ..Default::default()
    };
    let visible_paths = Arc::new(
        crate::codebase::ts_source::VisiblePathSnapshot::new_observed(
            &root,
            Some(Arc::clone(&observer)),
        ),
    );
    let mut shared =
        SharedTraversalContext::prepare_with_snapshot_session_check_and_framework_plan(
            root.clone(),
            None,
            None,
            build_plan,
            crate::codebase::dependencies::SnapshotTraversalPreparation {
                config: None,
                visible_paths,
                session: Arc::clone(&session),
                include_check_plan: false,
                needs_reverse_graph: false,
                covering_ownership: false,
                framework_plan:
                    crate::codebase::testing_analysis::plan::FrameworkPreparationPlan::for_graph(
                        build_plan,
                    ),
            },
        )
        .unwrap();
    let baseline_work = observer.snapshot().work;
    let baseline = baseline_work.get("manifest.parses").copied().unwrap_or(0);
    let baseline_hits = baseline_work
        .get("manifest.cache_hits")
        .copied()
        .unwrap_or(0);
    // Config, tsconfig, and workspace manifests are canonicalized during
    // preparation, before any lazy or symbol traversal begins.
    assert!(baseline > 0, "{baseline_work:#?}");

    no_mistakes::ast::with_request_parse_cache(|| {
        let mut lazy = traverse_args(root.clone(), vec![PathBuf::from("src/app.tsx")]);
        lazy.relationships = vec![RelationshipArg::Import];
        lazy.depth = Some(1);
        collect_and_filter_entries_shared(&lazy, Direction::Deps, &root, &mut shared).unwrap();
        let after_first = observer.snapshot().work["manifest.parses"];
        assert_eq!(after_first, baseline);

        lazy.depth = Some(2);
        collect_and_filter_entries_shared(&lazy, Direction::Deps, &root, &mut shared).unwrap();
        let mut symbol = traverse_args(root.clone(), vec![PathBuf::from("src/app.tsx#App")]);
        symbol.relationships = vec![RelationshipArg::Import];
        collect_and_filter_entries_shared(&symbol, Direction::Dependents, &root, &mut shared)
            .unwrap();

        let work = observer.snapshot().work;
        assert_eq!(work["manifest.parses"], baseline, "{work:#?}");
        assert_eq!(
            work.get("manifest.cache_hits").copied().unwrap_or_default(),
            baseline_hits,
            "{work:#?}",
        );
    });
}
