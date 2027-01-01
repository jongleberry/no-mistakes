use super::{check_file, diagnostics_with_graph, RULE_ID};
use no_mistakes_core::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_and_sources, CheckFactPlan,
};
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, GraphBuildPlan, GraphFiles};
use no_mistakes_core::codebase::rules::shared_pending_id::{check_with_files, required_files};
use no_mistakes_core::codebase::ts_resolver::{normalize_path, TsConfig};
use no_mistakes_core::codebase::ts_source::{discover_files, FileInventory, SourceStore};
use no_mistakes_core::config::v2::{load_v2_config, Unanalyzable};
use std::path::PathBuf;
use std::sync::Arc;

fn fixture_dir() -> PathBuf {
    crate::test_support::ensure_installed();
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/react-no-shared-pending-id")
}

#[test]
fn saved_fixture_reports_only_real_cases_and_unanalyzable_package_hook() {
    let base = fixture_dir();
    let root = normalize_path(&base.join("fixture"));
    let config = load_v2_config(&root, Some(&base.join("configs/check.yml"))).unwrap();
    let files = discover_files(&root, &[]);
    let sources = Arc::new(SourceStore::new(Arc::new(FileInventory::from_paths(
        &files,
    ))));
    let plan = CheckFactPlan {
        shared_pending_id_paths: required_files(&config, &files).unwrap(),
        ..Default::default()
    };
    let facts = collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        plan.shared_pending_id_paths.iter().cloned().collect(),
        Vec::new(),
        plan,
        None,
        Arc::clone(&sources),
    );
    let graph_files = GraphFiles::from_files(files.clone());
    let graph = DepGraph::build_with_plan_files_config_and_facts(
        &root,
        &TsConfig::default(),
        GraphBuildPlan {
            imports: true,
            ..Default::default()
        },
        &graph_files,
        None,
        Some(&facts),
    )
    .unwrap();
    let diagnostics = diagnostics_with_graph(
        &root,
        &config,
        &files,
        (Some(&facts), Some(&graph)),
        &sources,
        None,
        false,
    )
    .unwrap();
    let finding_files: Vec<&str> = diagnostics
        .findings
        .iter()
        .map(|f| f.file.as_str())
        .collect();
    assert_eq!(
        finding_files,
        vec![
            "child-table.tsx",
            "custom-hook-list.tsx",
            "forwarded-hook-actions.tsx",
            "renamed-bindings.tsx",
            "two-row-list.tsx",
        ],
        "findings: {:#?}",
        diagnostics.findings
    );
    assert!(
        diagnostics
            .findings
            .iter()
            .any(|f| f.file == "custom-hook-list.tsx" && f.message.contains("use-row-mutation.ts")),
        "expected cross-file release site citation: {:#?}",
        diagnostics.findings
    );
    assert!(
        diagnostics
            .findings
            .iter()
            .any(|f| f.file == "forwarded-hook-actions.tsx"
                && f.message.contains("use-row-mutation.ts")),
        "expected forwarded hook release site citation: {:#?}",
        diagnostics.findings
    );
    assert!(
        diagnostics
            .findings
            .iter()
            .any(|f| f.file == "child-table.tsx" && f.message.contains("parent-list.tsx")),
        "expected cross-file parent release site citation: {:#?}",
        diagnostics.findings
    );
    let advisory_files: Vec<&str> = diagnostics
        .advisories
        .iter()
        .map(|a| a.file.as_str())
        .collect();
    assert_eq!(
        advisory_files,
        vec!["unanalyzable-package-hook.tsx"],
        "advisories: {:#?}",
        diagnostics.advisories
    );
    assert_eq!(
        diagnostics.advisories[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn check_with_files_matches_single_file_findings_and_missing_facts_error() {
    let base = fixture_dir();
    let root = normalize_path(&base.join("fixture"));
    let config = load_v2_config(&root, Some(&base.join("configs/check.yml"))).unwrap();
    let files = discover_files(&root, &[]);
    let findings = check_with_files(&root, &config, &files).unwrap();
    let found_files: Vec<&str> = findings.iter().map(|f| f.file.as_str()).collect();
    assert_eq!(
        found_files,
        vec!["renamed-bindings.tsx", "two-row-list.tsx"]
    );

    let sources = Arc::new(SourceStore::new(Arc::new(FileInventory::from_paths(
        &files,
    ))));
    let Err(err) = check_file(
        &root,
        &root.join("two-row-list.tsx"),
        None,
        &sources,
        None,
        Unanalyzable::Advise,
    ) else {
        panic!("expected missing-facts error");
    };
    assert!(err.to_string().contains(RULE_ID), "{err}");
}
