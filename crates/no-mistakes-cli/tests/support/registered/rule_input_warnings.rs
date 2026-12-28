use no_mistakes_core::check_runner;

fn has_failures(results: &check_runner::CheckResults) -> bool {
    results.has_blocking_incomplete()
        || !results.react.is_empty()
        || !results.queues.is_empty()
        || !results.rules.is_empty()
        || !results.integration.is_empty()
}

fn check(config: &str, only: &[&str]) -> check_runner::CheckResults {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../test-cases/codebase-analysis/rule-input-warnings/fixture",
    );
    check_runner::run_all_with_options(
        root,
        Some(config.into()),
        None,
        false,
        false,
        check_runner::AnalysisOptions {
            only: only.iter().map(|id| (*id).to_owned()).collect(),
            ..Default::default()
        },
    )
    .unwrap()
}

#[test]
fn empty_and_unsupported_selectors_warn_without_failing() {
    let report = check("unsupported.yml", &[]);
    assert!(!has_failures(&report));
    assert!(report.rules.is_empty());
    assert_eq!(report.warnings.len(), 10);
    insta::assert_snapshot!("unsupported_sources", report.warnings.join("\n"));
}

#[test]
fn mixed_supported_or_disabled_selectors_are_quiet() {
    let report = check("supported.yml", &[]);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert!(!has_failures(&report));
}

#[test]
fn only_selected_applications_warn() {
    let report = check("unsupported.yml", &["duplication"]);
    assert_eq!(report.warnings.len(), 1);
    assert!(report.warnings[0].starts_with("duplication: include"));
}

#[test]
fn graph_only_checks_keep_their_discovered_inputs() {
    let report = check("graph.yml", &[]);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
}

#[test]
fn annotation_does_not_read_standalone_sql() {
    let report = check("annotation.yml", &[]);
    assert_eq!(report.warnings.len(), 1);
    assert!(report.warnings[0].starts_with("postgres-require-query-annotation: include"));
}

#[test]
fn inferred_project_globs_use_the_prepared_root() {
    let report = check("inferred.yml", &[]);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
}

#[test]
fn skipped_directories_follow_the_individual_rule_scope() {
    let report = check("skipped.yml", &[]);
    assert!(!has_failures(&report));
    assert_eq!(report.warnings.len(), 2, "{:?}", report.warnings);
    for rule in ["test-no-skips", "postgres-sql-statement-policy"] {
        assert!(report.warnings.iter().any(|w| w.starts_with(rule)));
    }
}

#[test]
fn sql_inputs_require_an_active_scan() {
    let report = check("scan-options.yml", &[]);
    assert!(!has_failures(&report));
    let names: Vec<_> = report
        .warnings
        .iter()
        .map(|w| w.split(':').next().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "rollback-executors-only",
            "rollback-sql-only",
            "statements-sql-only",
            "lock-sql-only",
        ]
    );
}

#[test]
fn selectors_respect_complexity_skips_and_mutation_test_scope() {
    let report = check("narrow.yml", &[]);
    assert_eq!(report.warnings.len(), 2, "{:?}", report.warnings);
    insta::assert_snapshot!("narrow_sources", report.warnings.join("\n"));
}
