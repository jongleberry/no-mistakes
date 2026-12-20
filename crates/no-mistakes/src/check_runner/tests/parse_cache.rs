use super::run_all;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

#[test]
fn aggregate_check_releases_cached_asts_after_extract() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/playwright/html-id-rule-composition/html-disabled-unique");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);

    no_mistakes::ast::with_request_parse_cache(|| {
        let _guard = no_mistakes::diagnostics::InvocationGuard::install(Arc::clone(&observer));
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

#[test]
fn postgres_rules_share_one_prepared_ts_parse() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/conflict-ordering/shared-prepared");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);

    let result = {
        let _guard = no_mistakes::diagnostics::InvocationGuard::install(Arc::clone(&observer));
        run_all(root, None, None).unwrap()
    };
    let work = observer.snapshot().work;

    assert!(result.rules.is_empty(), "{:#?}", result.rules);
    assert_eq!(work.get("parse.files"), Some(&1), "{work:#?}");
    assert_eq!(
        work.get("parse.files_after_extract"),
        Some(&1),
        "rules must not parse again after the shared extract: {work:#?}"
    );
}

#[test]
fn postgres_offset_rule_reuses_the_requested_prepared_projection() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/no-offset/legacy-single-pass");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);

    let result = {
        let _guard = no_mistakes::diagnostics::InvocationGuard::install(Arc::clone(&observer));
        run_all(root, None, None).unwrap()
    };
    let work = observer.snapshot().work;

    assert!(result.rules.is_empty(), "{:#?}", result.rules);
    assert_eq!(work.get("parse.files"), Some(&1), "{work:#?}");
    assert_eq!(
        work.get("parse.files_after_extract"),
        Some(&1),
        "the prepared SQL projection parses its host exactly once: {work:#?}"
    );
}

#[test]
fn supplemental_call_sources_collect_facts_once() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/rules/finite-set-consistency/call-literals/supplemental-skipped");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let results = {
        let _guard = no_mistakes::diagnostics::InvocationGuard::install(Arc::clone(&observer));
        run_all(root, None, None).unwrap()
    };
    let work = observer.snapshot().work;
    assert_eq!(work.get("check.fact_collections"), Some(&1), "{work:#?}");
    assert_eq!(work.get("check.prepare.catalog"), Some(&1), "{work:#?}");
    assert_eq!(work.get("check.prepare.independent"), Some(&1), "{work:#?}");
    assert_eq!(work.get("graph.builds"), Some(&1), "{work:#?}");
    assert_eq!(
        work.get("parse.files_after_extract"),
        work.get("parse.files")
    );
    assert!(results
        .rules
        .iter()
        .any(|finding| { finding.rule == no_mistakes::codebase::rules::FINITE_SET_CONSISTENCY }));

    // The alternate saved config makes the skipped call source supplemental.
    // That config builds no graph. fact_collections ignores the call-only pass,
    // so the supplemental path's own parse attempt is the once-only proof.
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let session =
        no_mistakes::codebase::analysis_session::AnalysisSession::new(Some(Arc::clone(&observer)));
    let supplemental_root = fixture.path().canonicalize().unwrap();
    let result = {
        let _guard = no_mistakes::diagnostics::InvocationGuard::install(Arc::clone(&observer));
        super::super::run_all::run_all_with_session_options(
            &session,
            supplemental_root.clone(),
            Some(fixture.path().join(".no-mistakes-supplemental.yml")),
            None,
            false,
            false,
            super::super::run_all::AnalysisOptions {
                effort: None,
                include_sql_verdicts: false,
                ..Default::default()
            },
        )
        .unwrap()
    };
    let work = observer.snapshot().work;
    let call_source = no_mistakes::codebase::ts_resolver::normalize_path(
        &supplemental_root.join("generated/schedules.test.mts"),
    );
    let parse_attempts = session.work_snapshot().parse_attempts;
    assert!(
        parse_attempts
            .get(&call_source)
            .is_some_and(|count| *count == 1),
        "{parse_attempts:#?}"
    );
    assert_eq!(work.get("check.fact_collections"), Some(&1), "{work:#?}");
    assert_eq!(work.get("check.prepare.catalog"), Some(&1), "{work:#?}");
    assert_eq!(work.get("check.prepare.independent"), Some(&1), "{work:#?}");
    assert!(!work.contains_key("graph.builds"), "{work:#?}");
    assert_eq!(
        work.get("parse.files_after_extract"),
        work.get("parse.files")
    );
    assert!(result
        .rules
        .iter()
        .any(|finding| { finding.rule == no_mistakes::codebase::rules::FINITE_SET_CONSISTENCY }));
}

#[test]
fn prepare_join_serial_time_does_not_exceed_its_wall_time() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/rules/finite-set-consistency/call-literals/supplemental-skipped");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let observer = no_mistakes::diagnostics::InvocationObserver::with_progress(true, true);
    let results = {
        let _guard = no_mistakes::diagnostics::InvocationGuard::install(Arc::clone(&observer));
        run_all(root, None, None).unwrap()
    };
    assert!(results
        .rules
        .iter()
        .any(|finding| { finding.rule == no_mistakes::codebase::rules::FINITE_SET_CONSISTENCY }));

    let snapshot = observer.snapshot();
    let wall = snapshot
        .timings
        .iter()
        .find(|timing| {
            timing.label == "check.prepare"
                && timing.kind == no_mistakes::diagnostics::TimingKind::Serial
        })
        .expect("check.prepare records the join wall")
        .duration;
    let serial = snapshot
        .timings
        .iter()
        .filter(|timing| {
            timing.label.starts_with("check.prepare")
                && timing.kind == no_mistakes::diagnostics::TimingKind::Serial
        })
        .map(|timing| timing.duration)
        .sum::<Duration>();
    // serial covers only check.prepare; the branch kind assertions protect the fix.
    assert!(
        serial <= wall,
        "prepare serial {serial:?} exceeded wall {wall:?}: {:#?}",
        snapshot.timings
    );
    for label in ["check.prepare.catalog", "check.prepare.independent"] {
        let timing = snapshot
            .timings
            .iter()
            .find(|timing| timing.label == label)
            .unwrap_or_else(|| panic!("missing {label} in {:#?}", snapshot.timings));
        assert_eq!(
            timing.kind,
            no_mistakes::diagnostics::TimingKind::Parallel,
            "{label} must not add into the prepare wall"
        );
        assert!(
            timing.duration <= wall,
            "{label} {:?} exceeded wall {wall:?}",
            timing.duration
        );
    }
    assert_eq!(snapshot.work.get("check.prepare.catalog"), Some(&1));
    assert_eq!(snapshot.work.get("check.prepare.independent"), Some(&1));
}

#[test]
fn lint_suppressions_and_call_graph_share_one_ast_parse() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/forbidden-lint-suppressions/fixture/shared");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let result = {
        let _guard = no_mistakes::diagnostics::InvocationGuard::install(Arc::clone(&observer));
        run_all(root, None, None).unwrap()
    };
    assert!(result
        .rules
        .iter()
        .any(|f| f.rule == "forbidden-lint-suppressions"));
    assert!(result.rules.iter().any(|f| f.rule == "forbidden-calls"));
    let work = observer.snapshot().work;
    assert_eq!(work.get("parse.files"), Some(&1), "{work:#?}");
    assert_eq!(work.get("parse.files_after_extract"), Some(&1), "{work:#?}");
}

#[cfg(feature = "test-instrumentation")]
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
            super::super::run_all::run_all_with_session_options(
                &session,
                root.clone(),
                None,
                None,
                false,
                false,
                crate::check_runner::AnalysisOptions::default(),
            )
            .unwrap()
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
            super::super::run_all::run_all_with_session_options(
                &session,
                root,
                None,
                None,
                false,
                false,
                crate::check_runner::AnalysisOptions::default(),
            )
            .unwrap()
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
        super::super::run_all::run_all_with_session_options(
            &session,
            root.clone(),
            None,
            None,
            false,
            false,
            super::super::run_all::AnalysisOptions::default(),
        )
        .unwrap()
    };
    let live_scan: Vec<_> = results
        .rules
        .iter()
        .filter(|finding| finding.rule == "test-no-live-repository-scan")
        .collect();
    let correspondence: Vec<_> = results
        .rules
        .iter()
        .filter(|finding| finding.rule == "test-correspondence")
        .collect();
    assert_eq!(live_scan.len(), 2, "{:#?}", results.rules);
    assert!(live_scan.iter().all(|f| f.file != "src/excluded.rs"));
    assert_eq!(correspondence.len(), 3, "{:#?}", results.rules);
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
    let opts = super::super::run_all::AnalysisOptions::default();
    let results = super::super::run_all::run_all_with_session_options(
        &session,
        root.clone(),
        None,
        None,
        false,
        false,
        opts,
    )
    .unwrap();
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
