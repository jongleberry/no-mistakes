use super::*;
use no_mistakes::codebase::rules::rule_selectors::RuleSelection;
use std::path::{Path, PathBuf};

fn prepare_default(
    session: &no_mistakes::codebase::analysis_session::AnalysisSession,
    root: &Path,
    deadlines: bool,
) -> anyhow::Result<prepared::PreparedCheckInputs> {
    let selection = RuleSelection::default();
    prepared::prepare_with_session(
        session,
        root,
        None,
        None,
        None,
        &selection,
        prepared::PrepareFlags {
            deadlines,
            allow_shrink_base: None,
        },
    )
}

#[test]
fn standalone_preparation_parses_each_config_once_across_distinct_selections() {
    let source = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/parser-count/playwright-multi-selection"),
    );
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();

    no_mistakes::ast::begin_parse_count(&root);
    let session = no_mistakes::codebase::analysis_session::AnalysisSession::disabled();
    let prepared = prepare_default(&session, &root, false).unwrap();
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

#[test]
fn standalone_preparation_keeps_same_root_config_scopes_distinct() {
    let fixture = crate::test_support::materialize_gitignore_fixture("integration-aggregate");
    crate::test_support::git_init(fixture.path());
    crate::test_support::git_add_all(fixture.path());
    let root = fixture.path().canonicalize().unwrap();
    let session = no_mistakes::codebase::analysis_session::AnalysisSession::disabled();

    let automatic = prepare_default(&session, &root, false).unwrap();
    let explicit = prepared::prepare_with_session(
        &session,
        &root,
        Some(Path::new("explicit.no-mistakes.yml")),
        None,
        None,
        &RuleSelection::default(),
        prepared::PrepareFlags {
            deadlines: false,
            allow_shrink_base: None,
        },
    )
    .unwrap();

    assert!(automatic.config.tests.playwright.configs.is_none());
    assert!(explicit.config.tests.playwright.configs.is_some());
}

#[test]
fn standalone_preparation_keeps_same_root_tsconfig_scopes_distinct() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/symbols-output/fixture"),
    );
    let session = no_mistakes::codebase::analysis_session::AnalysisSession::disabled();

    prepare_default(&session, &root, false).unwrap();
    let error = prepared::prepare_with_session(
        &session,
        &root,
        None,
        Some(Path::new("tsconfig-invalid.json")),
        None,
        &RuleSelection::default(),
        prepared::PrepareFlags {
            deadlines: false,
            allow_shrink_base: None,
        },
    )
    .err()
    .expect("an explicit malformed tsconfig must not reuse the automatic scope");

    assert!(format!("{error:#}").contains("tsconfig-invalid.json"));
}

#[test]
fn preparation_builds_at_most_one_workspace_projection() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/unique-exports-basic/fixture"),
    );
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let session = no_mistakes::codebase::analysis_session::AnalysisSession::new(Some(
        std::sync::Arc::clone(&observer),
    ));

    prepare_default(&session, &root, false).unwrap();

    assert_eq!(observer.snapshot().work["workspace.builds"], 1);
}

#[test]
fn explicit_tsconfig_without_playwright_skips_workspace_projection() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/queries/fixture"),
    );
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let session = no_mistakes::codebase::analysis_session::AnalysisSession::new(Some(
        std::sync::Arc::clone(&observer),
    ));

    prepared::prepare_with_session(
        &session,
        &root,
        None,
        Some(Path::new("tsconfig.json")),
        None,
        &RuleSelection::default(),
        prepared::PrepareFlags {
            deadlines: false,
            allow_shrink_base: None,
        },
    )
    .unwrap();

    assert_eq!(observer.snapshot().work.get("workspace.builds"), None);
}

fn case_root(rel: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases")
            .join(rel),
    )
}

fn git_sha_fail_root() -> PathBuf {
    case_root("rules/no-test-git-sha/fixture/fail")
}

fn workspace_builds(root: &Path, deadlines: bool) -> Option<u64> {
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let session = no_mistakes::codebase::analysis_session::AnalysisSession::new(Some(
        std::sync::Arc::clone(&observer),
    ));
    prepare_default(&session, root, deadlines).unwrap();
    observer.snapshot().work.get("workspace.builds").copied()
}

#[test]
fn filesystem_only_config_skips_workspace_projection() {
    assert_eq!(workspace_builds(&git_sha_fail_root(), false), None);
}

#[test]
fn filesystem_only_config_skips_workspace_when_deadlines_have_no_runner_configs() {
    assert_eq!(workspace_builds(&git_sha_fail_root(), true), None);
}

#[test]
fn declared_runner_configs_build_workspace_only_for_deadline_evidence() {
    let root = case_root("integration-tests/declared-deadlines/fixture");
    assert_eq!(workspace_builds(&root, false), None);
    assert_eq!(workspace_builds(&root, true), Some(1));
}

#[test]
fn prepared_embedded_sql_rule_builds_workspace_for_catalog() {
    let root = case_root("rules/postgres-idempotent-insert/fixture/fail");
    assert_eq!(workspace_builds(&root, false), Some(1));
}

#[test]
fn filesystem_only_check_matches_standalone_filesystem_findings() {
    let root = git_sha_fail_root();
    let config_path = root.join(".no-mistakes.yml");
    let aggregate = run_all(root.clone(), Some(config_path.clone()), None).unwrap();
    let standalone =
        no_mistakes::codebase::rules::run_filesystem_rules(&root, Some(&config_path)).unwrap();
    assert_eq!(
        aggregate.rules, standalone,
        "{:?}\n{standalone:?}",
        aggregate.rules
    );
}

#[test]
fn duplicate_body_scope_preparation_keeps_test_programs_off_the_preparing_thread() {
    let source = crate::test_support::rule_fixture_root("test-no-duplicate-bodies")
        .with_file_name("review")
        .join("worker-ownership");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let fixture_root = fixture.path().canonicalize().unwrap();
    let session = no_mistakes::codebase::analysis_session::AnalysisSession::new(None);

    no_mistakes::ast::with_owned_request_parse_cache(|| {
        let prepared = prepare_default(&session, &fixture_root, false).unwrap();
        let cache = no_mistakes::ast::current_request_parse_cache().unwrap();
        for name in ["circle.test.ts", "triangle.test.js"] {
            let path = fixture_root.join(name);
            assert!(prepared.test_body_selection.paths.contains(&path));
            assert!(
                !cache.contains_path(&path),
                "{name} was parsed during scope preparation"
            );
        }
    });

    no_mistakes::ast::begin_parse_count(&fixture_root);
    let report = run_all(fixture_root.clone(), None, None).unwrap();
    let counts = no_mistakes::ast::finish_parse_count(&fixture_root);
    assert!(report.incomplete.is_empty(), "{:?}", report.incomplete);
    assert_eq!(report.rules.len(), 1, "{:?}", report.rules);
    for name in [
        "circle.test.ts",
        "triangle.test.js",
        "settings.test.ts",
        "vitest.config.ts",
    ] {
        let path = fixture_root.join(name);
        assert_eq!(counts.get(&path), Some(&1), "{counts:?}");
    }
}

#[test]
fn prepared_commonjs_config_parse_is_reused_during_fact_collection() {
    let source = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/parser-count/commonjs-config"),
    );
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let config = root.join("vitest.config.js");

    no_mistakes::ast::begin_parse_count(&root);
    let report = run_all(root.clone(), None, None).unwrap();
    let counts = no_mistakes::ast::finish_parse_count(&root);
    assert!(report.incomplete.is_empty(), "{:?}", report.incomplete);
    assert_eq!(report.rules.len(), 1, "{:?}", report.rules);
    assert_eq!(report.rules[0].rule, "vitest-project-policy");
    assert_eq!(counts.get(&config), Some(&1), "{counts:?}");
}

#[test]
fn ownerless_recovery_reuses_prepared_facts_without_second_parse() {
    let source = case_root("check-baseline/partial-coverage-preservation/legacy-ownerless-fixed");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let session =
        no_mistakes::codebase::analysis_session::AnalysisSession::new(Some(observer.clone()));

    no_mistakes::ast::begin_parse_count(&root);
    let report = run_all::run_all_with_session_options(
        &session,
        root.clone(),
        None,
        None,
        false,
        false,
        run_all::AnalysisOptions::default(),
    )
    .unwrap();
    let counts = no_mistakes::ast::finish_parse_count(&root);
    let ratchet = report.baseline_ratchet.as_ref().expect("ratchet report");
    assert_eq!(ratchet.stale.len(), 1, "{ratchet:?}");
    for name in ["src/caller.ts", "lib/helper.ts"] {
        let path = root.join(name);
        assert_eq!(counts.get(&path), Some(&1), "{counts:?}");
    }
    let work = observer.snapshot().work;
    assert_eq!(
        work.get("parse.files"),
        work.get("parse.files_after_extract"),
        "ownerless recovery must not parse files after extract: {work:?}"
    );
}

#[test]
fn standalone_builder_preservation_reuses_prepared_facts_without_second_parse() {
    let source = case_root("check-baseline/partial-coverage-preservation/standalone-builder");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    run_all::write_baseline(
        root.clone(),
        None,
        None,
        false,
        false,
        run_all::AnalysisOptions::default(),
    )
    .unwrap();

    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let session =
        no_mistakes::codebase::analysis_session::AnalysisSession::new(Some(observer.clone()));
    no_mistakes::ast::begin_parse_count(&root);
    let report = run_all::run_all_with_session_options(
        &session,
        root.clone(),
        Some(root.join("narrow.yml")),
        None,
        false,
        false,
        run_all::AnalysisOptions::default(),
    )
    .unwrap();
    let counts = no_mistakes::ast::finish_parse_count(&root);
    let ratchet = report.baseline_ratchet.as_ref().expect("ratchet report");
    assert!(ratchet.stale.is_empty(), "{ratchet:?}");
    for name in ["builder/builder.ts", "src/clean.ts"] {
        let path = root.join(name);
        assert_eq!(counts.get(&path), Some(&1), "{counts:?}");
    }
    let work = observer.snapshot().work;
    assert_eq!(
        work.get("parse.files"),
        work.get("parse.files_after_extract"),
        "standalone builder preservation must not parse files after extract: {work:?}"
    );
}

#[test]
fn check_parses_each_playwright_page_object_once() {
    let source = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/playwright-page-objects"),
    );
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();

    no_mistakes::ast::begin_parse_count(&root);
    let report = run_all(
        root.clone(),
        Some(root.join("boundary.no-mistakes.yml")),
        None,
    )
    .unwrap();
    let counts = no_mistakes::ast::finish_parse_count(&root);

    let files: Vec<&str> = report.rules.iter().map(|rule| rule.file.as_str()).collect();
    assert_eq!(files, ["e2e/settings.spec.ts"], "{:#?}", report.rules);
    for rel in [
        "e2e/settings.spec.ts",
        "e2e/settings-page.ts",
        "e2e/support/base-page.ts",
        "e2e/support/navigation.ts",
        "e2e/support/test.ts",
        "e2e/support/routes.ts",
        "e2e/support/invoices-page.ts",
    ] {
        assert_eq!(
            counts.get(&root.join(rel)),
            Some(&1),
            "{rel} parse count mismatch: {counts:#?}"
        );
    }
    assert!(counts.values().all(|count| *count == 1), "{counts:#?}");
}
