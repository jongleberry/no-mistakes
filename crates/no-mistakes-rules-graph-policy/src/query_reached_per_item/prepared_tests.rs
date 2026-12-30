use no_mistakes_core::ast;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_sources_and_session, CheckFactPlan,
};
use no_mistakes_core::codebase::config::config_from_loaded_v2;
use no_mistakes_core::codebase::dependencies::graph::{
    prepare_graph_config_with_test_filter, ts_fact_plan_and_context_for_plan_with_prepared,
    DepGraph, PreparedCheckFactGraphBuildRequest, TsFactLookup,
};
use no_mistakes_core::codebase::rules::run::prepared_tsconfig_catalog;
use no_mistakes_core::codebase::rules::try_canonical_graph_plan;
use no_mistakes_core::codebase::test_filter::TestFileFilter;
use no_mistakes_core::codebase::ts_resolver::{
    normalize_path, resolve_tsconfig_from_visible_and_sources,
};
use no_mistakes_core::codebase::ts_source::{discover_files_from_visible, VisiblePathSnapshot};
use no_mistakes_core::config::v2::load_v2_config_from_visible;
use no_mistakes_core::diagnostics::InvocationObserver;
use no_mistakes_core::test_support::materialize_saved_fixture;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[test]
fn per_item_graph_projection_reuses_each_source_and_parse() {
    crate::tests::ensure_installed();
    for fixture in ["fixture", "targets-fixture", "callbacks-fixture"] {
        assert_prepared_per_item_projection(fixture);
    }
}

#[test]
fn prepared_per_item_audit_marks_only_allowances_suppressing_actual_findings() {
    crate::tests::ensure_installed();
    let saved =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check/unused-allow-entries");
    assert_prepared_projection(saved, true, |_, _, count| assert!(count > 0));
}

fn assert_prepared_per_item_projection(fixture: &str) {
    let saved = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/query-reached-per-item")
        .join(fixture);
    assert_prepared_projection(saved, false, |_, _, count| assert!(count > 0));
}

#[test]
fn per_item_alone_resolves_callback_initialization_imports() {
    crate::tests::ensure_installed();
    for (fixture, importer, specifier, writer, expected_findings) in [
        (
            "callback-init-workspace",
            "src/registry.mts",
            "@fixture/setup",
            "packages/setup/override.mjs",
            3,
        ),
        (
            "callback-init-awaited",
            "src/registry.mts",
            "./override.mjs",
            "src/override.mjs",
            6,
        ),
        (
            "callback-init-sibling",
            "src/start.mts",
            "./override.mjs",
            "src/override.mjs",
            3,
        ),
    ] {
        let saved = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/query-reached-per-item")
            .join(fixture);
        assert_prepared_projection(saved, false, |root, graph, count| {
            assert_eq!(count, expected_findings, "{fixture}");
            assert_eq!(
                graph.resolved_import_file(&root.join(importer), specifier),
                Some(root.join(writer).as_path()),
                "{fixture}"
            );
            assert_eq!(
                graph.resolved_import_file(&root.join("src/isolated-registry.mts"), specifier),
                None
            );
            if importer == "src/start.mts" {
                assert_eq!(
                    graph.resolved_import_file(&root.join(importer), "./entry.mjs"),
                    Some(root.join("src/entry.mts").as_path())
                );
            }
        });
    }
}

fn assert_prepared_projection(
    saved: PathBuf,
    audit: bool,
    inspect: impl FnOnce(&Path, &DepGraph, usize),
) {
    let materialized = materialize_saved_fixture(&saved);
    let root = normalize_path(materialized.path());
    let observer = InvocationObserver::new(true);
    let snapshot = VisiblePathSnapshot::new_observed(&root, Some(Arc::clone(&observer)));
    let visible = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);
    let session = AnalysisSession::new(Some(Arc::clone(&observer)));
    let config = load_v2_config_from_visible(&root, None, &visible).unwrap();
    let tsconfig =
        resolve_tsconfig_from_visible_and_sources(None, &root, &visible, &sources).unwrap();
    let catalog =
        prepared_tsconfig_catalog(&root, None, &tsconfig, &visible, &sources, Some(&config));
    let graph_plan = try_canonical_graph_plan(&config).unwrap().unwrap();
    let codebase = config_from_loaded_v2(&root, None, &config);
    let prepared = prepare_graph_config_with_test_filter(
        &root,
        graph_plan,
        &codebase,
        &config,
        &snapshot,
        TestFileFilter::new(&root, &config),
    )
    .unwrap();
    let (mut demand, context) =
        ts_fact_plan_and_context_for_plan_with_prepared(&root, graph_plan, &prepared);
    demand.per_item_calls = true;
    let files = discover_files_from_visible(&root, &[], &visible);
    ast::begin_parse_count(&root);
    let plan = CheckFactPlan {
        graph: demand,
        graph_context: context,
        ..Default::default()
    };
    let facts = collect_check_facts_with_graph_files_playwright_sources_and_session(
        &session,
        &root,
        (files.clone(), files.clone()),
        plan,
        None,
        Arc::clone(&sources),
    );
    let request = PreparedCheckFactGraphBuildRequest {
        root: &root,
        tsconfig: &tsconfig,
        tsconfig_catalog: &catalog,
        plan: graph_plan,
        files,
        config_path: None,
        facts: &facts,
        playwright: None,
        prepared: &prepared,
    };
    let graph = DepGraph::build_with_prepared_check_facts_and_session(request, session).unwrap();
    let before = sources.physical_read_count();
    let run = || {
        super::check_with_graph_and_session(
            &root,
            &config,
            &graph,
            &facts,
            Some(&sources),
            None,
            &mut Vec::new(),
        )
        .unwrap()
    };
    let findings = run();
    inspect(&root, &graph, findings.len());
    if audit {
        assert_eq!(findings.len(), 2, "{findings:?}");
        assert_eq!(findings[0].rule, "unused-allow-entry");
        assert_eq!(
            findings[0].import.as_deref(),
            Some("query-reached-per-item")
        );
        assert!(findings
            .iter()
            .any(|f| f.message.contains("src/entry.mts:900#read")));
        assert!(findings
            .iter()
            .any(|f| f.target.as_deref() == Some("src/missing.mts#retired")));
    }
    let expected_reads = before + usize::from(audit);
    assert_eq!(sources.physical_read_count(), expected_reads);
    assert_eq!(run().len(), findings.len());
    assert_eq!(sources.physical_read_count(), expected_reads);
    let parses = ast::finish_parse_count(&root);
    let reads = observer.source_read_snapshot();
    if audit {
        assert_eq!(reads.get(&root.join(".no-mistakes.yml")), Some(&1));
    }
    for path in facts.graph_file_universe() {
        if facts.get_ts_facts(path).is_some() {
            assert_eq!(parses.get(path), Some(&1), "{parses:#?}");
            assert_eq!(reads.get(path), Some(&1), "{reads:#?}");
        }
    }
}
