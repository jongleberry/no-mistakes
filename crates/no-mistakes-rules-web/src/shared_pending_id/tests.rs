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

fn run_dir(
    dir: &str,
    config_name: &str,
) -> no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics {
    let base = fixture_dir();
    let root = normalize_path(&base.join(dir));
    let config = load_v2_config(&root, Some(&base.join("configs").join(config_name))).unwrap();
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
    diagnostics_with_graph(
        &root,
        &config,
        &files,
        (Some(&facts), Some(&graph)),
        &sources,
        None,
        false,
    )
    .unwrap()
}

#[test]
fn coverage_fixture_exercises_cross_module_locks_clears_and_escapes() {
    let diagnostics = run_dir("coverage", "check.yml");
    // Both inline forms report the release statement, just like a child action.
    for (guard, release) in [(69, 75), (83, 89)] {
        assert!(diagnostics
            .findings
            .iter()
            .any(|finding| finding.file == "inline-and-prop-bool.tsx"
                && finding.line == guard
                && finding.message.contains(&format!("line {release}."))));
    }
    let findings: Vec<(&str, usize)> = diagnostics
        .findings
        .iter()
        .map(|f| (f.file.as_str(), f.line))
        .collect();
    let advisories: Vec<(&str, usize)> = diagnostics
        .advisories
        .iter()
        .map(|a| (a.file.as_str(), a.line))
        .collect();
    assert_eq!(
        findings,
        vec![
            ("barrel-and-namespace.tsx", 20),
            ("barrel-and-namespace.tsx", 105),
            ("barrel-and-namespace.tsx", 120),
            ("inline-and-prop-bool.tsx", 69),
            ("inline-and-prop-bool.tsx", 83),
            ("inline-and-prop-bool.tsx", 114),
            ("inline-and-prop-bool.tsx", 117),
            ("more-cases.tsx", 24),
            ("more-cases.tsx", 27),
            ("more-cases.tsx", 30),
            ("more-cases.tsx", 33),
            ("more-cases.tsx", 147),
            ("prop-bool-row.tsx", 25),
        ],
        "findings: {:#?}\nadvisories: {:#?}",
        diagnostics.findings,
        diagnostics.advisories
    );
    assert_eq!(
        advisories,
        vec![
            ("barrel-and-namespace.tsx", 59),
            ("inline-and-prop-bool.tsx", 128),
        ],
        "advisories: {:#?}",
        diagnostics.advisories
    );
    assert!(diagnostics
        .advisories
        .iter()
        .any(|a| a.file == "barrel-and-namespace.tsx" && a.message.contains("useOpaqueHook")));
    assert!(diagnostics
        .advisories
        .iter()
        .any(|a| a.file == "inline-and-prop-bool.tsx" && a.message.contains("setter")));

    let disabled = run_dir("coverage-disabled-parse-error", "parse-error.yml");
    assert!(disabled.findings.is_empty(), "{:#?}", disabled.findings);
    assert!(disabled.advisories.is_empty(), "{:#?}", disabled.advisories);
}

#[test]
fn namespace_imports_reach_binding_and_reexport_helpers() {
    let diagnostics = run_dir("coverage", "check.yml");
    // Both inline forms report the release statement, just like a child action.
    for (guard, release) in [(69, 75), (83, 89)] {
        assert!(diagnostics
            .findings
            .iter()
            .any(|finding| finding.file == "inline-and-prop-bool.tsx"
                && finding.line == guard
                && finding.message.contains(&format!("line {release}."))));
    }
    let has_finding = |file: &str, line: usize, cite: &str| {
        diagnostics
            .findings
            .iter()
            .any(|f| f.file == file && f.line == line && f.message.contains(cite))
    };
    let has_finding_in_range = |file: &str, start: usize, end: usize| {
        diagnostics
            .findings
            .iter()
            .any(|f| f.file == file && (start..=end).contains(&f.line))
    };

    assert!(
        has_finding("more-cases.tsx", 30, "hooks/raw.ts:42"),
        "expected Export::From -> Export::Namespace finding: {:#?}",
        diagnostics.findings
    );
    assert!(
        has_finding("more-cases.tsx", 33, "hooks/raw.ts:11"),
        "expected Export::Local namespace finding: {:#?}",
        diagnostics.findings
    );
    assert!(
        !has_finding_in_range("more-cases.tsx", 115, 140),
        "expected export * read-only helper to keep saveSix quiet: {:#?}",
        diagnostics.findings
    );
    assert!(
        !has_finding_in_range("barrel-and-namespace.tsx", 31, 50),
        "expected direct Export::Namespace hook with isBusy to stay quiet: {:#?}",
        diagnostics.findings
    );
}

#[test]
fn review_regressions() {
    let result = run_dir("review", "check.yml");
    let findings: Vec<_> = result.findings.iter().map(|x| x.file.as_str()).collect();
    let advisories: Vec<_> = result.advisories.iter().map(|x| x.file.as_str()).collect();
    let inline = result
        .findings
        .iter()
        .find(|x| x.file == "inline.tsx")
        .map(|x| x.message.contains("line 15."));
    let safe_advice = result
        .findings
        .iter()
        .all(|x| !x.message.contains("clear conditionally"));
    assert_eq!(
        (findings, advisories, inline, safe_advice),
        (
            vec![
                "alias.tsx",
                "and.tsx",
                "arrow.tsx",
                "block.tsx",
                "callback.tsx",
                "chain.tsx",
                "child-and.tsx",
                "child-lock.tsx",
                "declarators.tsx",
                "early.tsx",
                "expression.tsx",
                "get.tsx",
                "hook-lock.tsx",
                "imported.tsx",
                "inline.tsx",
                "local.tsx",
                "member.tsx",
                "namespace.tsx",
                "promise.tsx",
                "resolve.tsx",
                "shadow-helper.tsx",
                "shadow.tsx"
            ],
            vec![
                "unknown-action.tsx",
                "unknown-array.tsx",
                "unknown-bool.tsx",
                "unknown-child.tsx",
                "unknown-component.tsx",
                "unknown-direct.tsx",
                "unknown-object.tsx",
                "unknown-whole.tsx"
            ],
            Some(true),
            true
        )
    );
}

#[test]
fn follow_up_guard_binding_and_write_order() {
    let diagnostics = run_dir("follow-up", "check.yml");
    let release = diagnostics
        .findings
        .iter()
        .find(|x| x.file == "clear-first.tsx")
        .map(|x| x.message.contains("line 11."));
    let findings: Vec<_> = diagnostics
        .findings
        .iter()
        .map(|x| x.file.as_str())
        .collect();
    let unknown: Vec<_> = diagnostics
        .advisories
        .iter()
        .map(|x| x.file.as_str())
        .collect();
    assert_eq!(
        (findings, unknown),
        (
            vec![
                "arrow.tsx",
                "bool-reversed.tsx",
                "bool-transition.tsx",
                "child-local.tsx",
                "child-transition.tsx",
                "clear-first.tsx",
                "forward.tsx",
                "import-before.tsx",
                "namespace-before.tsx",
                "other-transition.tsx",
                "read-before.tsx",
                "separate-work.tsx",
                "unrelated.tsx"
            ],
            vec![
                "curried.tsx",
                "imported.tsx",
                "multi-function.tsx",
                "multi.tsx",
                "prop-action.tsx",
                "unknown-child.tsx",
                "unknown-wrapped-child.tsx"
            ]
        )
    );
    assert_eq!(release, Some(true));
}

#[test]
fn row_bindings_and_forwarded_locks() {
    let diagnostics = run_dir("bindings", "check.yml");
    let findings: Vec<_> = diagnostics
        .findings
        .iter()
        .map(|x| x.file.as_str())
        .collect();
    let unknown: Vec<_> = diagnostics
        .advisories
        .iter()
        .map(|x| x.file.as_str())
        .collect();
    assert_eq!(
        (findings, unknown),
        (
            vec![
                "alias.tsx",
                "aria.tsx",
                "array-rest.tsx",
                "array.tsx",
                "body.tsx",
                "child.tsx",
                "computed.tsx",
                "entries.tsx",
                "named-arrow.tsx",
                "named.tsx",
                "object.tsx",
                "prop-body.tsx",
                "prop.tsx",
                "rest.tsx",
                "unrelated.tsx"
            ],
            vec![
                "cell.tsx",
                "child-dynamic.tsx",
                "dynamic.tsx",
                "opaque.tsx",
                "string.tsx",
                "template.tsx"
            ]
        )
    );
}
