use no_mistakes::check_runner::run_all_with_evidence;
use no_mistakes::check_runner::CheckResults;
use no_mistakes::codebase::analysis_session::AnalysisSession;
use no_mistakes::codebase::rules::RuleFinding;
use no_mistakes::playwright::rules::{
    PLAYWRIGHT_COVERAGE, PLAYWRIGHT_PREFER_TEST_ID_LOCATORS, PLAYWRIGHT_UNIQUE_HTML_IDS,
    PLAYWRIGHT_UNIQUE_TEST_IDS,
};
use std::path::PathBuf;

fn run_all(
    root: PathBuf,
    config_path: Option<PathBuf>,
    tsconfig_path: Option<PathBuf>,
) -> anyhow::Result<CheckResults> {
    run_all_with_evidence(root, config_path, tsconfig_path, false, false)
}

fn aggregate_html_id_rule_composition(name: &str) -> Vec<RuleFinding> {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/playwright/html-id-rule-composition")
        .join(name);
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();

    run_all(root, None, None).unwrap().rules
}

#[test]
fn aggregate_html_id_uniqueness_does_not_enable_coverage() {
    let findings = aggregate_html_id_rule_composition("html-disabled-unique");
    assert!(findings.is_empty(), "{findings:?}");

    let findings = aggregate_html_id_rule_composition("html-disabled-duplicate");
    assert!(
        findings.iter().any(|finding| {
            finding.rule == PLAYWRIGHT_UNIQUE_HTML_IDS
                && finding.target.as_deref() == Some("id=duplicate-disabled")
        }),
        "{findings:?}"
    );
    assert!(
        findings
            .iter()
            .all(|finding| finding.rule == PLAYWRIGHT_UNIQUE_HTML_IDS),
        "{findings:?}"
    );

    let findings = aggregate_html_id_rule_composition("html-enabled-unique");
    assert!(
        findings.iter().any(|finding| {
            finding.rule == PLAYWRIGHT_COVERAGE
                && finding.target.as_deref() == Some("id=unique-enabled")
        }),
        "{findings:?}"
    );

    for (fixture, target) in [
        ("explicit-id-test-attribute", "id=explicit-test-id"),
        ("explicit-id-component-mapping", "id=explicit-component-id"),
    ] {
        let findings = aggregate_html_id_rule_composition(fixture);
        assert!(
            findings.iter().any(|finding| {
                finding.rule == PLAYWRIGHT_COVERAGE && finding.target.as_deref() == Some(target)
            }),
            "{fixture}: {findings:?}"
        );
    }
}

#[test]
fn aggregate_html_id_rule_targets_keep_coverage_isolated() {
    let findings = aggregate_html_id_rule_composition("multi-project-isolation");

    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn run_all_contextualizes_playwright_fact_plan_preparation_failures() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check-runner/invalid-playwright-fact-plan");

    let report = run_all(root, None, None).unwrap();
    assert!(!report.incomplete.is_empty());
    assert!(report.incomplete.iter().any(|failure| {
        failure.consumer == "playwright-coverage"
            && failure
                .file
                .as_ref()
                .is_some_and(|file| file.ends_with("playwright.config.ts"))
    }));
}

#[test]
fn run_all_includes_playwright_coverage_rules() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/nextjs-coverage/uncovered/fixture");

    let results = run_all(root, None, None).unwrap();

    assert!(!results.rules.is_empty());
    assert!(results
        .rules
        .iter()
        .any(|finding| finding.rule == PLAYWRIGHT_COVERAGE));
}

#[test]
fn run_all_includes_playwright_unique_test_id_rules() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/playwright-unique-test-ids/fixture");

    let results = run_all(root, None, None).unwrap();

    assert!(results.rules.iter().any(|finding| {
        finding.rule == PLAYWRIGHT_UNIQUE_TEST_IDS
            && finding.target.as_deref() == Some("data-testid=save")
    }));
}

#[test]
fn run_all_shares_visible_candidates_across_check_phases() {
    let dir =
        no_mistakes_core::test_support::materialize_gitignore_fixture("check-runner-snapshot");

    let results = run_all(dir.path().to_path_buf(), None, None).unwrap();
    let targets = results
        .rules
        .iter()
        .filter_map(|finding| finding.target.as_deref())
        .collect::<Vec<_>>();

    assert!(targets.contains(&"data-testid=visible-only"), "{targets:?}");
    assert!(
        !targets.contains(&"data-testid=ignored-only"),
        "{targets:?}"
    );
}

#[test]
fn run_all_includes_playwright_unique_html_id_rules() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/nextjs-html-ids/unique-html-ids/fixture");

    let results = run_all(root, None, None).unwrap();

    assert!(results.rules.iter().any(|finding| {
        finding.rule == PLAYWRIGHT_UNIQUE_HTML_IDS && finding.target.as_deref() == Some("id=save")
    }));
}

#[test]
fn run_all_includes_playwright_prefer_test_id_locator_rules() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/playwright-prefer-test-id-locators/fixture");

    let results = run_all(root, None, None).unwrap();
    let targets = results
        .rules
        .iter()
        .filter(|finding| finding.rule == PLAYWRIGHT_PREFER_TEST_ID_LOCATORS)
        .map(|finding| finding.target.as_deref())
        .collect::<Vec<_>>();

    assert_eq!(targets.len(), 5, "{targets:?}");
    assert!(targets.contains(&Some("data-pw=save-button")));
    assert!(targets.contains(&Some("data-pw=email-input")));
    assert!(targets.contains(&Some("data-pw=search-input")));
    assert!(targets.contains(&Some("data-pw=logo-image")));
    assert!(targets.contains(&Some("data-pw=help-button")));
}

#[test]
fn setup_retains_canonical_playwright_rule_facts_and_prerequisite_failures() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check/partial-playwright"),
    );
    for (config, failed) in [("valid.yml", false), (".no-mistakes.yml", true)] {
        let session = AnalysisSession::disabled();
        session.enable_partial_checks();
        let prepared = no_mistakes::check_runner::prepared::prepare_with_session(
            &session,
            &root,
            Some(&root.join(config)),
            None,
            None,
            &Default::default(),
            no_mistakes::check_runner::prepared::PrepareFlags {
                deadlines: false,
                allow_shrink_base: None,
            },
        )
        .unwrap();
        assert!(prepared.playwright.is_some());
        assert!(prepared.playwright_failure.is_none());
        let plan = no_mistakes::check_runner::run_all::setup::build(
            &session,
            &root,
            &prepared,
            (false, false),
            None,
        )
        .unwrap();
        assert!(plan.playwright_fact_plan.is_some());
        assert!(plan.fact_demand.needs_shared_facts());
        assert!(plan.filesystem_rules_enabled);
        assert!(plan.prepared_graph.is_none());
        let failures = session.check_failures();
        assert_eq!(!failures.is_empty(), failed, "{config}: {failures:?}");
        assert!(failures
            .iter()
            .all(|failure| failure.consumer == "playwright-coverage"
                && failure.property.as_deref() == Some("testDir")));
    }
}

#[test]
fn setup_derives_graph_only_playwright_facts_without_a_rule_projection() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/playwright/partial-config-failure"),
    );
    let session = AnalysisSession::disabled();
    session.enable_partial_checks();
    let prepared = no_mistakes::check_runner::prepared::prepare_with_session(
        &session,
        &root,
        Some(&root.join("graph-scopes-check.yml")),
        None,
        None,
        &Default::default(),
        no_mistakes::check_runner::prepared::PrepareFlags {
            deadlines: false,
            allow_shrink_base: None,
        },
    )
    .unwrap();
    assert!(prepared.playwright.is_none());
    assert!(prepared.playwright_failure.is_none());
    let plan = no_mistakes::check_runner::run_all::setup::build(
        &session,
        &root,
        &prepared,
        (false, false),
        None,
    )
    .unwrap();
    assert!(plan.prepared_graph.is_some());
    assert!(plan.playwright_fact_plan.is_some());
    assert!(plan.fact_demand.needs_shared_facts());
    assert!(plan.plan.graph.imports);
    let failures = session.check_failures();
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert_eq!(failures[0].consumer, "forbidden-dependencies");
    assert_eq!(failures[0].property.as_deref(), Some("testDir"));
}

#[test]
fn setup_does_not_retry_a_failed_playwright_prerequisite() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check-runner/unresolved-playwright-root");
    let session = AnalysisSession::disabled();
    let prepared = no_mistakes::check_runner::prepared::prepare_with_session(
        &session,
        &root,
        None,
        None,
        None,
        &Default::default(),
        no_mistakes::check_runner::prepared::PrepareFlags {
            deadlines: false,
            allow_shrink_base: None,
        },
    )
    .unwrap();
    assert!(prepared.playwright.is_none());
    assert!(prepared
        .playwright_failure
        .as_ref()
        .is_some_and(|message| message.contains("cannot infer the Next.js app root")));
    let plan = no_mistakes::check_runner::run_all::setup::build(
        &session,
        &root,
        &prepared,
        (false, false),
        None,
    )
    .unwrap();
    assert!(plan.playwright_fact_plan.is_none());
    assert!(!plan.fact_demand.needs_shared_facts());
    let failures = session.check_failures();
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert_eq!(failures[0].consumer, "playwright-coverage");
}

#[test]
fn aggregate_check_releases_cached_asts_after_extract() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/playwright/html-id-rule-composition/html-disabled-unique");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);

    no_mistakes::ast::with_request_parse_cache(|| {
        let _guard =
            no_mistakes::diagnostics::InvocationGuard::install(std::sync::Arc::clone(&observer));
        run_all(root, None, None).unwrap();
        assert_eq!(
            no_mistakes::ast::request_parse_cache_len(),
            0,
            "check must drop request-scoped OXC programs after extract"
        );
    });

    let work = observer.snapshot().work;
    let parse_files = *work.get("parse.files").expect("extract must parse files");
    assert!(parse_files > 0, "{work:#?}");
    assert_eq!(
        work.get("parse.files_after_extract").copied(),
        Some(parse_files),
        "domain checks must not parse after extract: {work:#?}"
    );
}

#[cfg(feature = "test-instrumentation")]
#[test]
fn standalone_preparation_parses_each_config_once_across_distinct_selections() {
    let source = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/parser-count/playwright-multi-selection"),
    );
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();

    no_mistakes::ast::begin_parse_count(&root);
    let session = AnalysisSession::disabled();
    let prepared = no_mistakes::check_runner::prepared::prepare_with_session(
        &session,
        &root,
        None,
        None,
        None,
        &Default::default(),
        no_mistakes::check_runner::prepared::PrepareFlags {
            deadlines: false,
            allow_shrink_base: None,
        },
    )
    .unwrap();
    let counts = no_mistakes::ast::finish_parse_count(&root);
    let expected = [
        root.join("playwright.admin.config.ts"),
        root.join("playwright.web.config.ts"),
    ];

    assert!(prepared.playwright.is_some());
    assert_eq!(counts.len(), expected.len(), "{counts:#?}");
    for path in expected {
        assert_eq!(counts.get(&path), Some(&1), "{counts:#?}");
    }
}
