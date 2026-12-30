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
    let root = normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/no-playwright-selector-scan/fixture"),
    );
    let all_files = discover_files(&root, &[]);
    let snapshot = VisiblePathSnapshot::from_paths(&root, &all_files);
    let tsconfig = TsConfig::default();
    let settings = load_settings(&root, None, &[], None).unwrap();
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
            facts: None,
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
