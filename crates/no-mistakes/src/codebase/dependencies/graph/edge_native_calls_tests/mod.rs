use super::*;
use crate::codebase::ts_resolver::TsConfig;
use std::path::{Path, PathBuf};

mod csharp;
mod rust;
mod swift;

pub(super) fn rel(root: &Path, path: &str) -> PathBuf {
    no_mistakes_invocation::RepoPath::resolve_os_path(root, path)
}

pub(super) fn fixture_dir(sub: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(&rel(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        &format!("fixtures/native-invocation-identities/{sub}"),
    ))
}

pub(super) fn build_native_graph(root: &Path, plan: GraphBuildPlan) -> DepGraph {
    let files = crate::codebase::ts_source::discover_visible_paths(root);
    let graph_files = GraphFiles::from_files(files);
    DepGraph::build_with_plan_files_config_and_facts(
        root,
        &TsConfig::default(),
        plan,
        &graph_files,
        None,
        None,
    )
    .expect("native graph build")
}

pub(super) fn sites_in_caller<'a>(
    graph: &'a DepGraph,
    file: &Path,
    caller: &str,
) -> Vec<&'a ResolvedCallSite> {
    graph
        .call_sites_in_file(file)
        .iter()
        .filter(|s| s.caller.as_deref() == Some(caller))
        .collect()
}

pub(super) fn has_call_edge(
    graph: &DepGraph,
    from_file: &Path,
    from_sym: &str,
    to_file: &Path,
    to_sym: &str,
) -> bool {
    let from = NodeId::symbol(from_file, from_sym);
    let to = NodeId::symbol(to_file, to_sym);
    graph
        .dependencies_of_node(&from)
        .is_some_and(|deps| deps.iter().any(|(n, k)| n == &to && *k == EdgeKind::Call))
}

#[test]
fn native_call_plan_merges_traversal_widening() {
    let mut plan = GraphBuildPlan {
        native_calls: true,
        native_call_traversal: Some(CallTraversal::File),
        ..Default::default()
    };
    plan.include(GraphBuildPlan {
        native_calls: true,
        native_call_traversal: Some(CallTraversal::File),
        ..Default::default()
    });
    assert_eq!(plan.native_call_traversal, Some(CallTraversal::File));
    plan.include(GraphBuildPlan {
        native_calls: true,
        native_call_traversal: Some(CallTraversal::Direct),
        ..Default::default()
    });
    assert_eq!(plan.native_call_traversal, Some(CallTraversal::Direct));
    plan.include(GraphBuildPlan {
        native_calls: true,
        native_call_traversal: Some(CallTraversal::Transitive),
        ..Default::default()
    });
    assert_eq!(plan.native_call_traversal, Some(CallTraversal::Transitive));

    // Enabled default (None -> Direct) merged with File must pick Direct in both orders.
    let default_plan = GraphBuildPlan {
        native_calls: true,
        native_call_traversal: None,
        ..Default::default()
    };
    let file_plan = GraphBuildPlan {
        native_calls: true,
        native_call_traversal: Some(CallTraversal::File),
        ..Default::default()
    };
    let mut default_then_file = default_plan;
    default_then_file.include(file_plan);
    assert_eq!(default_then_file.native_call_traversal, Some(CallTraversal::Direct));

    let mut file_then_default = file_plan;
    file_then_default.include(default_plan);
    assert_eq!(file_then_default.native_call_traversal, Some(CallTraversal::Direct));

    // Disabled plans stay neutral even when merging with File.
    let disabled = GraphBuildPlan::default();
    let mut disabled_then_file = disabled;
    disabled_then_file.include(file_plan);
    assert_eq!(disabled_then_file.native_call_traversal, Some(CallTraversal::File));
    let mut file_then_disabled = file_plan;
    file_then_disabled.include(disabled);
    assert_eq!(file_then_disabled.native_call_traversal, Some(CallTraversal::File));

    // Saved-fixture verification: merged default+File keeps cross-file edges.
    let root = fixture_dir("rust");
    let lib = rel(&root, "crates/app/src/lib.rs");
    let risky = rel(&root, "crates/app/src/risky_api.rs");
    let merged_graph = build_native_graph(&root, default_then_file);
    assert!(has_call_edge(&merged_graph, &lib, "same_name_and_aliases", &risky, "run"));
}

#[test]
fn native_syntax_gap_relevance_matches_file_range_and_ancestor_scopes() {
    let file_gap = NativeSyntaxGap {
        start_byte: 10,
        end_byte: 20,
        start_line: 2,
        end_line: 2,
        enclosing_scope: None,
        affects_file_scope: true,
        message: "broken import".to_string(),
    };
    assert!(file_gap.is_relevant_to(Some("healthy"), 100));

    let range_gap = NativeSyntaxGap {
        start_byte: 50,
        end_byte: 80,
        start_line: 5,
        end_line: 6,
        enclosing_scope: Some("Outer".to_string()),
        affects_file_scope: false,
        message: "error".to_string(),
    };
    assert!(range_gap.is_relevant_to(Some("Other"), 60));
    assert!(range_gap.is_relevant_to(Some("Outer::inner"), 100));
    assert!(range_gap.is_relevant_to(Some("Outer.inner"), 100));
    assert!(!range_gap.is_relevant_to(Some("OuterSibling"), 100));
    assert!(!range_gap.is_relevant_to(None, 100));

    let root_gap = NativeSyntaxGap {
        enclosing_scope: None,
        ..range_gap
    };
    assert!(root_gap.is_relevant_to(Some("Any"), 200));
}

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
    assert!(swift_default
        .files
        .values()
        .all(|f| f.invocations.invocations.is_empty()));
}
