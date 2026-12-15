use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn per_item_graph_projection_reuses_each_source_and_parse() {
    for fixture in ["fixture", "targets-fixture", "callbacks-fixture"] {
        assert_prepared_per_item_projection(fixture);
    }
}

#[test]
fn prepared_per_item_audit_marks_only_allowances_suppressing_actual_findings() {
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
            5,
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
    inspect: impl FnOnce(&std::path::Path, &crate::codebase::dependencies::graph::DepGraph, usize),
) {
    use crate::codebase::dependencies::graph::{
        DepGraph, PreparedCheckFactGraphBuildRequest, TsFactLookup,
    };
    let materialized = crate::test_support::materialize_saved_fixture(&saved);
    let root = crate::codebase::ts_resolver::normalize_path(materialized.path());
    let observer = crate::diagnostics::InvocationObserver::new(true);
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::new_observed(
        &root,
        Some(Arc::clone(&observer)),
    );
    let visible = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);
    let session =
        crate::codebase::analysis_session::AnalysisSession::new(Some(Arc::clone(&observer)));
    let config = crate::config::v2::load_v2_config_from_visible(&root, None, &visible).unwrap();
    let tsconfig = crate::codebase::ts_resolver::resolve_tsconfig_from_visible_and_sources(
        None, &root, &visible, &sources,
    )
    .unwrap();
    let catalog = super::run::prepared_tsconfig_catalog(
        &root,
        None,
        &tsconfig,
        &visible,
        &sources,
        Some(&config),
    );
    let graph_plan = super::try_canonical_graph_plan(&config).unwrap().unwrap();
    let codebase = crate::codebase::config::config_from_loaded_v2(&root, None, &config);
    let prepared = crate::codebase::dependencies::graph::prepare_graph_config_with_test_filter(
        &root,
        graph_plan,
        &codebase,
        &config,
        &snapshot,
        crate::codebase::test_filter::TestFileFilter::new(&root, &config),
    )
    .unwrap();
    let (mut demand, context) =
        crate::codebase::dependencies::graph::ts_fact_plan_and_context_for_plan_with_prepared(
            &root, graph_plan, &prepared,
        );
    demand.per_item_calls = true;
    let files = crate::codebase::ts_source::discover_files_from_visible(&root, &[], &visible);
    crate::ast::begin_parse_count(&root);
    let facts = crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_sources_and_session(
        &session, &root, (files.clone(), files.clone()),
        crate::codebase::check_facts::CheckFactPlan { graph: demand, graph_context: context, ..Default::default() },
        None, Arc::clone(&sources),
    );
    let graph = DepGraph::build_with_prepared_check_facts_and_session(
        PreparedCheckFactGraphBuildRequest {
            root: &root,
            tsconfig: &tsconfig,
            tsconfig_catalog: &catalog,
            plan: graph_plan,
            files,
            config_path: None,
            facts: &facts,
            playwright: None,
            prepared: &prepared,
        },
        session,
    )
    .unwrap();
    let before = sources.physical_read_count();
    let findings = super::query_reached_per_item::check_with_graph_and_session(
        &root,
        &config,
        &graph,
        &facts,
        Some(&sources),
        None,
        &mut Vec::new(),
    )
    .unwrap();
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
            .any(|finding| finding.message.contains("src/entry.mts:900#read")));
        assert!(findings
            .iter()
            .any(|finding| finding.target.as_deref() == Some("src/missing.mts#retired")));
    }
    assert_eq!(
        sources.physical_read_count(),
        before + usize::from(audit),
        "only the first allowance audit may read its config source"
    );
    let repeated = super::query_reached_per_item::check_with_graph_and_session(
        &root,
        &config,
        &graph,
        &facts,
        Some(&sources),
        None,
        &mut Vec::new(),
    )
    .unwrap();
    assert_eq!(repeated.len(), findings.len());
    assert_eq!(sources.physical_read_count(), before + usize::from(audit));
    let parses = crate::ast::finish_parse_count(&root);
    let reads = observer.source_read_snapshot();
    if audit {
        assert_eq!(reads.get(&root.join(".no-mistakes.yml")), Some(&1));
    }
    for path in facts.graph_file_universe() {
        if facts.get_ts_facts(path).is_none() {
            continue;
        }
        assert_eq!(parses.get(path), Some(&1), "{parses:#?}");
        assert_eq!(reads.get(path), Some(&1), "{reads:#?}");
    }
}
