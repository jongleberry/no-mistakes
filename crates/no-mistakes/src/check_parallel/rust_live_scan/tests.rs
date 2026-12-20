use crate::check_runner::run_all::run_all_with_session_options;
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
        run_all_with_session_options(
            &session,
            root.clone(),
            None,
            None,
            false,
            false,
            crate::check_runner::AnalysisOptions::default(),
        )
        .unwrap()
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
    let non_deferred = run_all_with_session_options(
        &non_deferred_session,
        root.clone(),
        Some(root.join(".no-mistakes-non-deferred.yml")),
        None,
        false,
        false,
        crate::check_runner::AnalysisOptions::default(),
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
    let results = run_all_with_session_options(
        &session,
        root.clone(),
        None,
        None,
        false,
        false,
        crate::check_runner::AnalysisOptions::default(),
    )
    .unwrap();
    let store = session.visible_paths(&root).source_store_for(&root);
    assert!(
        store.has_prepared_rust_scans(),
        "counter-fixture must exercise the deferred Rust scan path"
    );
    assert!(
        !super::split_config(
            &no_mistakes::config::v2::NoMistakesConfig::default(),
            false,
            &store
        )
        .1
    );
    assert!(results.rules.is_empty(), "{:#?}", results.rules);
    assert!(results.advisories.is_empty(), "{:#?}", results.advisories);
}
