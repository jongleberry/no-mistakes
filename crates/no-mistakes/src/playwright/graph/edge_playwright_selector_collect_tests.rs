// no-mistakes-disable-file test-correspondence: tests edge_playwright_selector_collect.rs, an included slice of edge_playwright_selectors.rs
use super::collect_playwright_selector_edges_with_graph;
use crate::codebase::analysis_session::PathInterner;
use crate::codebase::playwright_hooks::{PlaywrightGraphScope, PlaywrightSelectorEdgeInputs};
use crate::codebase::ts_resolver::{normalize_path, TsConfig};
use crate::codebase::ts_source::{discover_files, VisiblePathSnapshot};
use crate::playwright::config::test_support::load_settings;
use std::path::Path;

#[test]
fn empty_playwright_discovery_skips_app_selector_reads() {
    assert_no_reads(false);
}

#[test]
fn discovered_specs_without_selector_sources_skip_occurrence_reads() {
    assert_no_reads(true);
}

fn assert_no_reads(with_spec: bool) {
    let root = normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/no-playwright-selector-scan/fixture"),
    );
    let all_files = discover_files(&root, &[]);
    let snapshot = VisiblePathSnapshot::from_paths(&root, &all_files);
    let tsconfig = TsConfig::default();
    let mut settings = load_settings(&root, None, &[], None).unwrap();
    let facts = crate::codebase::ts_source::facts::TsFactMap::default();
    if with_spec {
        settings.test_include = vec!["src/entry.ts".into()];
        settings.selector_roots = vec!["absent".into()];
        let (tests, _) = crate::playwright::analysis::pipeline_setup::discover_graph_tests(
            &root,
            &settings,
            Some(&facts),
            &snapshot,
            None,
        )
        .unwrap();
        assert_eq!(tests.len(), 1);
        assert_eq!(tests[0].path, root.join("src/entry.ts"));
    }
    let interner = PathInterner::new();
    let scope = PlaywrightGraphScope {
        settings: std::slice::from_ref(&settings),
        ..Default::default()
    };
    let browser_setting_uses = std::sync::Mutex::new(Vec::new());

    let edges = collect_playwright_selector_edges_with_graph(
        &root,
        None,
        PlaywrightSelectorEdgeInputs {
            all_files: &all_files,
            facts: with_spec.then_some(&facts),
            partial_graph: None,
            catalog: None,
            graph_tsconfig: Some(&tsconfig),
            snapshot: &snapshot,
            prepared_settings: scope,
            interner: &interner,
            browser_setting_uses: &browser_setting_uses,
        },
    )
    .unwrap();

    assert!(edges.is_empty());
    assert_eq!(snapshot.source_store_for(&root).physical_read_count(), 0);
}
