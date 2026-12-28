use crate::test_support::registered::run_all_with_session_config;
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn deferred_rust_live_scan_matches_pre_deferral_rule_and_advisory_order() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/test-no-live-repository-scan/rust/shared-order");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();

    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let session =
        no_mistakes::codebase::analysis_session::AnalysisSession::new(Some(Arc::clone(&observer)));
    let deferred = {
        let _guard = no_mistakes::diagnostics::InvocationGuard::install(Arc::clone(&observer));
        run_all_with_session_config(&session, root.clone(), None).unwrap()
    };
    let store = session.visible_paths(&root).source_store_for(&root);
    assert!(
        store.has_prepared_rust_scans(),
        "fixture must exercise the deferred Rust scan path"
    );
    let work = observer.snapshot().work;
    assert_eq!(work.get("rust.syn_parses"), Some(&2), "{work:#?}");

    let deferred_fs_rules: Vec<_> = deferred
        .rules
        .iter()
        .filter(|finding| finding.rule != "test-correspondence")
        .cloned()
        .collect();
    let deferred_rule_ids: Vec<_> = deferred_fs_rules.iter().map(|f| f.rule.as_str()).collect();
    assert_eq!(
        deferred_rule_ids,
        vec!["test-no-live-repository-scan", "version-pin-consistency"],
        "{deferred_fs_rules:#?}"
    );
    let deferred_fs_advisories: Vec<_> = deferred
        .advisories
        .iter()
        .filter(|finding| finding.rule != "test-correspondence")
        .cloned()
        .collect();
    let deferred_advisory_ids: Vec<_> = deferred_fs_advisories
        .iter()
        .map(|f| f.rule.as_str())
        .collect();
    assert_eq!(
        deferred_advisory_ids,
        vec!["test-no-live-repository-scan", "version-pin-consistency"],
        "{deferred_fs_advisories:#?}"
    );

    let non_deferred_session = no_mistakes::codebase::analysis_session::AnalysisSession::disabled();
    let non_deferred = run_all_with_session_config(
        &non_deferred_session,
        root.clone(),
        Some(root.join(".no-mistakes-non-deferred.yml")),
    )
    .unwrap();
    assert!(
        !non_deferred_session
            .visible_paths(&root)
            .source_store_for(&root)
            .has_prepared_rust_scans(),
        "non-deferred config must not prepare Rust scans"
    );
    assert_eq!(deferred_fs_rules, non_deferred.rules);
    assert_eq!(deferred_fs_advisories, non_deferred.advisories);
}

#[test]
fn deferred_rust_live_scan_clean_counter_fixture_passes() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/test-no-live-repository-scan/rust/shared-order-clean");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let session = no_mistakes::codebase::analysis_session::AnalysisSession::disabled();
    let results = run_all_with_session_config(&session, root.clone(), None).unwrap();
    let store = session.visible_paths(&root).source_store_for(&root);
    assert!(
        store.has_prepared_rust_scans(),
        "counter-fixture must exercise the deferred Rust scan path"
    );
    assert!(results.rules.is_empty(), "{:#?}", results.rules);
    assert!(results.advisories.is_empty(), "{:#?}", results.advisories);
}

#[test]
fn deferred_rust_live_scan_deduplicates_overlapping_applications() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/test-no-live-repository-scan/rust/shared-overlapping");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let session =
        no_mistakes::codebase::analysis_session::AnalysisSession::new(Some(Arc::clone(&observer)));
    let results = {
        let _guard = no_mistakes::diagnostics::InvocationGuard::install(Arc::clone(&observer));
        run_all_with_session_config(&session, root.clone(), None).unwrap()
    };
    let store = session.visible_paths(&root).source_store_for(&root);
    assert!(
        store.has_prepared_rust_scans(),
        "fixture must exercise the deferred Rust scan path"
    );
    let live_findings: Vec<_> = results
        .rules
        .iter()
        .filter(|finding| finding.rule == "test-no-live-repository-scan")
        .collect();
    assert_eq!(live_findings.len(), 1, "{live_findings:#?}");
    assert_eq!(live_findings[0].file, "src/lib.rs");
    assert_eq!(
        live_findings[0].target.as_deref(),
        Some("entrypoint:PreparedGenericChecks::new")
    );
    let live_advisories: Vec<_> = results
        .advisories
        .iter()
        .filter(|finding| finding.rule == "test-no-live-repository-scan")
        .collect();
    assert_eq!(live_advisories.len(), 1, "{live_advisories:#?}");
    assert_eq!(live_advisories[0].file, "src/broken.rs");
    assert_eq!(live_advisories[0].target.as_deref(), Some("unanalyzable"));
    let work = observer.snapshot().work;
    assert_eq!(
        work.get("rust.syn_parses"),
        Some(&2),
        "overlapping Rust scans must reuse the shared Rust syntax parse: {work:#?}"
    );
    assert_eq!(store.rust_parse_count(), 2);
}
