use super::super::{
    graph_config_options_for_plan_with_config_and_session, DepGraph, GraphBuildPlan,
    GraphEdgeBuildInputs, GraphFiles, SuppliedFactPolicy,
};
use super::fixture_dir;
use crate::codebase::ts_resolver::TsConfig;

#[test]
fn dotnet_and_swift_facts_collect_once_and_skip_invocations_when_off() {
    let dotnet_root = fixture_dir("dotnet");
    let dotnet_files = crate::codebase::ts_source::discover_visible_paths(&dotnet_root);
    let dotnet_graph_files = GraphFiles::from_files(dotnet_files.clone());
    let dotnet_plan = GraphBuildPlan {
        dotnet: true,
        http: true,
        routes: true,
        native_calls: true,
        ..Default::default()
    };
    let dotnet_options = graph_config_options_for_plan_with_config_and_session(
        &dotnet_root,
        dotnet_plan,
        None,
        None,
        Some(dotnet_graph_files.all()),
    );
    crate::codebase::dotnet::test_support::begin_fact_collection_count(&dotnet_root);
    let session = crate::codebase::analysis_session::AnalysisSession::new(None);
    let _ = DepGraph::build_with_plan_files_options_and_facts(
        GraphEdgeBuildInputs {
            route_projection: Default::default(),
            root: &dotnet_root,
            tsconfig: &TsConfig::default(),
            tsconfig_catalog: None,
            plan: dotnet_plan,
            graph_files: &dotnet_graph_files,
            workspace: None,
            config_options: dotnet_options.as_ref(),
            playwright_settings: Default::default(),
            config_path: None,
            dotnet_facts: None,
            swift_facts: None,
            swift_reverse_seeds: None,
            import_resolution_cache: None,
            visible_paths: None,
            workflow_documents: None,
            interner: session.interner_arc(),
        },
        None,
        SuppliedFactPolicy::FillSparse,
        session,
    )
    .expect("dotnet graph build");
    assert_eq!(
        crate::codebase::dotnet::test_support::finish_fact_collection_count(&dotnet_root),
        1
    );

    let dotnet_cfg = crate::config::v2::load_v2_config(&dotnet_root, None).unwrap();
    let dotnet_projects =
        crate::codebase::dotnet::configured_projects(&dotnet_root, &dotnet_cfg.tests.dotnet);
    let dotnet_default = crate::codebase::dotnet::collect_dotnet_facts_with_sources(
        &dotnet_root,
        &dotnet_files,
        &dotnet_projects,
        None,
    );
    assert!(!dotnet_default.invocations_collected);
    assert!(!dotnet_default.files.is_empty());
    assert!(dotnet_default
        .files
        .values()
        .all(|f| f.invocations.invocations.is_empty()));

    let swift_root = fixture_dir("swift");
    let swift_files = crate::codebase::ts_source::discover_visible_paths(&swift_root);
    let swift_graph_files = GraphFiles::from_files(swift_files.clone());
    let swift_plan = GraphBuildPlan {
        swift: true,
        http: true,
        routes: true,
        native_calls: true,
        ..Default::default()
    };
    let swift_options = graph_config_options_for_plan_with_config_and_session(
        &swift_root,
        swift_plan,
        None,
        None,
        Some(swift_graph_files.all()),
    );
    crate::codebase::swift::test_support::begin_fact_collection_count(&swift_root);
    let session = crate::codebase::analysis_session::AnalysisSession::new(None);
    let _ = DepGraph::build_with_plan_files_options_and_facts(
        GraphEdgeBuildInputs {
            route_projection: Default::default(),
            root: &swift_root,
            tsconfig: &TsConfig::default(),
            tsconfig_catalog: None,
            plan: swift_plan,
            graph_files: &swift_graph_files,
            workspace: None,
            config_options: swift_options.as_ref(),
            playwright_settings: Default::default(),
            config_path: None,
            dotnet_facts: None,
            swift_facts: None,
            swift_reverse_seeds: None,
            import_resolution_cache: None,
            visible_paths: None,
            workflow_documents: None,
            interner: session.interner_arc(),
        },
        None,
        SuppliedFactPolicy::FillSparse,
        session,
    )
    .expect("swift graph build");
    assert_eq!(
        crate::codebase::swift::test_support::finish_fact_collection_count(&swift_root),
        1
    );

    let swift_cfg = crate::config::v2::load_v2_config(&swift_root, None).unwrap();
    let swift_default = crate::codebase::swift::collect_swift_facts_with_toolchain(
        &swift_root,
        &swift_files,
        &swift_cfg.tests.swift.packages,
        None,
        None,
    );
    assert!(!swift_default.invocations_collected);
    assert!(!swift_default.files.is_empty());
    assert!(swift_default
        .files
        .values()
        .all(|f| f.invocations.invocations.is_empty()));
}
