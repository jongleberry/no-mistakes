use crate::test_support::registered::{
    prepare_default_with_session, run_all_with_session, run_all_with_session_config,
};
use no_mistakes::check_runner::{run_all_with_evidence, CheckResults};
use std::path::PathBuf;
use std::sync::Arc;

fn run_all(
    root: PathBuf,
    config_path: Option<PathBuf>,
    tsconfig_path: Option<PathBuf>,
) -> anyhow::Result<CheckResults> {
    run_all_with_evidence(root, config_path, tsconfig_path, false, false)
}

#[test]
fn vitest_runner_and_project_policy_share_prepared_parses() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/vitest-project-policy/fixture/shared-prepared");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let session =
        no_mistakes::codebase::analysis_session::AnalysisSession::new(Some(Arc::clone(&observer)));
    no_mistakes::ast::begin_parse_count(&root);
    let result = {
        let _guard = no_mistakes::diagnostics::InvocationGuard::install(Arc::clone(&observer));
        no_mistakes::ast::with_owned_request_parse_cache(|| {
            run_all_with_session(&session, root.clone()).unwrap()
        })
    };
    assert!(result
        .rules
        .iter()
        .any(|finding| finding.rule == "vitest-project-policy"));
    assert!(result
        .rules
        .iter()
        .any(|finding| finding.rule == "forbidden-calls"));
    let work = observer.snapshot().work;
    assert_eq!(
        work.get("parse.files_after_extract"),
        work.get("parse.files"),
        "{work:#?}"
    );
    let counts = no_mistakes::ast::finish_parse_count(&root);
    let reads = session.work_snapshot().source_reads;
    for file in ["vitest.config.ts", "helper.ts", "unit.test.ts"] {
        assert_eq!(counts.get(&root.join(file)), Some(&1), "{counts:#?}");
        assert_eq!(reads.get(&root.join(file)), Some(&1), "{reads:#?}");
    }
}

#[test]
fn repeated_session_checks_do_not_reuse_another_roots_policy() {
    let session = no_mistakes::codebase::analysis_session::AnalysisSession::new(None);
    for (case, violations) in [("missing", 1), ("pass", 0)] {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/vitest-project-policy/fixture")
            .join(case)
            .canonicalize()
            .unwrap();
        let results = no_mistakes::ast::with_request_parse_cache(|| {
            run_all_with_session(&session, root).unwrap()
        });
        assert_eq!(
            results.rules.len(),
            violations,
            "{case}: {:?}",
            results.rules
        );
    }
}

#[test]
fn duplicate_body_directives_obey_audit_parse_demand_and_accounting() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/test-no-duplicate-bodies/review/audit")
        .canonicalize()
        .unwrap();
    for (config, parses, findings) in [("ignore.yml", 0, 0), (".no-mistakes.yml", 1, 1)] {
        let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
        let result = {
            let _guard = no_mistakes::diagnostics::InvocationGuard::install(Arc::clone(&observer));
            run_all(root.clone(), Some(root.join(config)), None).unwrap()
        };
        assert_eq!(result.rules.len(), findings, "{config}");
        let work = observer.snapshot().work;
        assert_eq!(
            work.get("parse.files").copied().unwrap_or(0),
            parses,
            "{config}: {work:?}"
        );
    }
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
        let prepared = prepare_default_with_session(&session, &fixture_root).unwrap();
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
fn advisory_coverage_patch_reuses_single_ts_parse_for_declaration_baselines() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/coverage-patch/fixture/advisory-declarations");
    let fixture = crate::test_support::materialize_saved_fixture(&source.join("base"));
    let root = fixture.path().canonicalize().unwrap();
    let git = git2::Repository::init(&root).unwrap();
    let mut index = git.index().unwrap();
    index
        .add_all(["*"], git2::IndexAddOption::DEFAULT, None)
        .unwrap();
    index.write().unwrap();
    let tree = git.find_tree(index.write_tree().unwrap()).unwrap();
    let author = git2::Signature::now("Fixture", "fixture@example.invalid").unwrap();
    git.commit(Some("HEAD"), &author, &author, "base", &tree, &[])
        .unwrap();

    std::fs::copy(
        source.join("initial/src/service.ts"),
        root.join("src/service.ts"),
    )
    .unwrap();
    std::fs::copy(
        source.join("initial/coverage.lcov"),
        root.join("coverage.lcov"),
    )
    .unwrap();
    std::fs::copy(
        source.join("initial/ts-legacy-baseline.json"),
        root.join("baseline.json"),
    )
    .unwrap();

    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let result = {
        let _guard = no_mistakes::diagnostics::InvocationGuard::install(Arc::clone(&observer));
        run_all(root.clone(), Some(root.join("shared-parse.yml")), None).unwrap()
    };
    let report = result
        .baseline_ratchet
        .expect("baseline ratchet must be present");
    assert!(!report.has_failures(), "{report:#?}");
    assert_eq!(report.baselined.len(), 1, "{report:#?}");
    assert_ne!(
        report.baselined[0].fingerprint, "8e8aff59055c07e88a581d6735116b85",
        "enclosing declaration must scope the TS coverage fingerprint"
    );

    let work = observer.snapshot().work;
    assert_eq!(work.get("parse.files"), Some(&1), "{work:#?}");
    assert_eq!(
        work.get("parse.files_after_extract"),
        Some(&1),
        "advisory coverage declaration lookup must not trigger a second TS parse: {work:#?}"
    );
}

#[test]
fn check_runner_reuses_shared_rust_parses_for_live_repository_scan() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/test-no-live-repository-scan/rust/shared");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let session =
        no_mistakes::codebase::analysis_session::AnalysisSession::new(Some(Arc::clone(&observer)));
    let results = {
        let _guard = no_mistakes::diagnostics::InvocationGuard::install(Arc::clone(&observer));
        run_all_with_session(&session, root.clone()).unwrap()
    };
    let live_scan: Vec<_> = results
        .rules
        .iter()
        .filter(|finding| finding.rule == "test-no-live-repository-scan")
        .collect();
    assert_eq!(live_scan.len(), 2, "{:#?}", results.rules);
    assert!(live_scan.iter().all(|f| f.file != "src/excluded.rs"));
    assert_eq!(
        results
            .rules
            .iter()
            .filter(|finding| finding.rule == "test-correspondence")
            .count(),
        3,
        "{:#?}",
        results.rules
    );
    let work = observer.snapshot().work;
    assert_eq!(
        work.get("rust.syn_parses"),
        Some(&3),
        "live-repository scan must reuse the shared Rust syntax parse: {work:#?}"
    );
    assert_eq!(
        session
            .visible_paths(&root)
            .source_store_for(&root)
            .rust_parse_count(),
        3
    );
}

#[test]
fn deferred_rust_live_scan_failure_keeps_filesystem_findings() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/test-no-live-repository-scan/rust/shared-missing-baseline");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let session =
        no_mistakes::codebase::analysis_session::AnalysisSession::new(Some(Arc::clone(&observer)));
    let _guard = no_mistakes::diagnostics::InvocationGuard::install(Arc::clone(&observer));
    let results = run_all_with_session(&session, root.clone()).unwrap();
    let has_rule = |id, file| results.rules.iter().any(|f| f.rule == id && f.file == file);
    let has_inc = |c, needle| {
        results
            .incomplete
            .iter()
            .any(|f| f.consumer == c && f.message.contains(needle))
    };
    assert!(has_rule("rust-no-inline-tests", "src/lib.rs"));
    assert!(has_rule("test-correspondence", "src/lib.rs"));
    assert!(!results
        .rules
        .iter()
        .any(|f| f.rule == "test-no-live-repository-scan"));
    assert!(
        has_inc("test-no-live-repository-scan", "missing-baseline.json"),
        "{:#?}",
        results.incomplete
    );
    assert!(!results
        .incomplete
        .iter()
        .any(|f| f.consumer == "filesystem"));
    assert!(has_inc("forbidden-calls", "src/broken.ts"));
    assert!(session
        .visible_paths(&root)
        .source_store_for(&root)
        .has_prepared_rust_scans());
}

#[test]
fn duplicate_body_standalone_filesystem_rules_share_comment_and_body_parse() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/test-no-duplicate-bodies/review/comments")
        .canonicalize()
        .unwrap();
    no_mistakes::ast::begin_parse_count(&root);
    let findings =
        no_mistakes::codebase::rules::filesystem_dispatch::run_filesystem_rules(&root, None)
            .unwrap();
    let counts = no_mistakes::ast::finish_parse_count(&root);
    assert!(findings
        .iter()
        .any(|finding| finding.rule == "test-no-duplicate-bodies"));
    assert_eq!(
        counts.get(&root.join("comments.test.js")),
        Some(&1),
        "{counts:?}"
    );
}

#[test]
fn duplication_and_duplicate_bodies_share_single_ts_parse() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/duplication/fixture/duplicate-test-bodies");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let config = root.join("both.yml");
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let session =
        no_mistakes::codebase::analysis_session::AnalysisSession::new(Some(Arc::clone(&observer)));
    no_mistakes::ast::begin_parse_count(&root);
    let result = {
        let _guard = no_mistakes::diagnostics::InvocationGuard::install(Arc::clone(&observer));
        run_all_with_session_config(&session, root.clone(), Some(config.clone())).unwrap()
    };
    let rules: Vec<_> = result.rules.iter().map(|f| f.rule.as_str()).collect();
    assert_eq!(rules, ["test-no-duplicate-bodies"], "{:#?}", result.rules);
    let work = observer.snapshot().work;
    assert_eq!(
        work.get("parse.files_after_extract"),
        work.get("parse.files"),
        "{work:#?}"
    );
    let counts = no_mistakes::ast::finish_parse_count(&root);
    let reads = session.work_snapshot().source_reads;
    for file in ["exact/alpha.test.ts", "exact/beta.test.ts"] {
        assert_eq!(counts.get(&root.join(file)), Some(&1), "{counts:#?}");
        assert_eq!(reads.get(&root.join(file)), Some(&1), "{reads:#?}");
    }

    no_mistakes::ast::begin_parse_count(&root);
    let standalone = no_mistakes::codebase::rules::filesystem_dispatch::run_filesystem_rules(
        &root,
        Some(&config),
    )
    .unwrap();
    let standalone_counts = no_mistakes::ast::finish_parse_count(&root);
    let standalone_rules: Vec<_> = standalone.iter().map(|f| f.rule.as_str()).collect();
    assert_eq!(
        standalone_rules,
        ["test-no-duplicate-bodies"],
        "{standalone:#?}"
    );
    for file in ["exact/alpha.test.ts", "exact/beta.test.ts"] {
        assert_eq!(
            standalone_counts.get(&root.join(file)),
            Some(&1),
            "{standalone_counts:#?}"
        );
    }
}
