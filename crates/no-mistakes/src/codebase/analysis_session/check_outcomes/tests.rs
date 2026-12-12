use super::*;

#[test]
fn failed_saved_source_only_invalidates_consumers_that_need_it() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check-consumer-isolation");
    let broken = root.join("broken.ts");
    let clean = root.join("clean.ts");
    let session = AnalysisSession::disabled();
    session.enable_partial_checks();
    session.register_check_demand("needs-broken", [broken.clone()]);
    session.register_check_demand("needs-clean", [clean]);
    let source = session.read_source(&broken).unwrap();
    assert!(source.contains("export const broken"));
    session.record_check_source_failure(&broken, "failed to parse source");
    session.record_check_source_failure(&broken, "failed to parse source");
    assert!(!session.check_consumer_ready("needs-broken"));
    assert!(session.check_consumer_ready("needs-clean"));
    let failures = session.check_failures();
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].file.as_ref(), Some(&broken));
    assert_eq!(failures[0].consumer, "needs-broken");
    assert_eq!(
        serde_json::to_value(&failures[0]).unwrap().get("property"),
        None
    );
}

#[test]
fn standalone_errors_remain_errors_and_partial_siblings_survive() {
    let session = AnalysisSession::disabled();
    assert!(session
        .capture_check_result::<()>("broken", Err(anyhow::anyhow!("bad options")))
        .is_err());
    session.enable_partial_checks();
    assert_eq!(
        session
            .capture_check_result::<()>("broken", Err(anyhow::anyhow!("bad options")))
            .unwrap(),
        None
    );
    assert_eq!(
        session.capture_check_result("healthy", Ok(7)).unwrap(),
        Some(7)
    );
    assert_eq!(
        session.check_failures(),
        vec![CheckFailure::new("broken", "bad options")]
    );
}

#[test]
fn scoped_ledgers_share_resources_without_failure_leakage() {
    let session = AnalysisSession::disabled();
    session.enable_partial_checks();
    session.record_check_failure(CheckFailure::new("rule", "failed in first scope"));
    let scoped = session.scoped_checks();
    assert!(std::sync::Arc::ptr_eq(
        &session.resources,
        &scoped.resources
    ));
    assert!(scoped.partial_checks_enabled());
    assert!(scoped.check_failures().is_empty());
    assert!(scoped.check_consumer_ready("rule"));
    scoped.record_check_failure(CheckFailure::new("other", "second scope"));
    assert_eq!(session.check_failures().len(), 1);
    assert!(session.check_consumer_ready("other"));
}

#[test]
fn late_demands_replay_known_source_failure() {
    let session = AnalysisSession::disabled();
    let file = PathBuf::from("/repo/broken.ts");
    session.record_check_source_failure(&file, "parse failed");
    session.register_check_demand("late", [file.clone()]);
    assert_eq!(session.check_failures()[0].file, Some(file));
}

#[test]
fn typed_source_failure_retains_structured_location() {
    let session = AnalysisSession::disabled();
    session.enable_partial_checks();
    let file = PathBuf::from("/repo/broken.ts");
    let error =
        crate::codebase::check_outcome::CheckInputFailure::source(file.clone(), "parse failed");
    session
        .capture_check_result::<()>("consumer", Err(error.into()))
        .unwrap();
    assert_eq!(session.check_failures()[0].file, Some(file));
}

#[test]
fn vitest_declared_scan_failure_gaps_only_the_unreadable_helper() {
    let session = AnalysisSession::disabled();
    let helper = PathBuf::from("helpers/broken.ts");
    let failure = CheckFailure {
        consumer: "vitest-project-policy".into(),
        file: Some(helper.clone()),
        property: Some("declared".into()),
        message: "cannot parse configured source".into(),
    };
    let fileless = CheckFailure {
        consumer: "vitest-project-policy".into(),
        file: None,
        property: Some("declared".into()),
        message: "catalog unreadable".into(),
    };
    let diagnostics = crate::codebase::testing_analysis::vitest_policy::Diagnostics {
        findings: Vec::new(),
        incomplete: vec![failure.clone(), fileless.clone()],
        ..Default::default()
    };
    session.set_prepared_vitest_project_policy(std::sync::Arc::new(diagnostics));
    assert!(session.check_failure_has_analysis_gaps(&failure));
    assert!(!session.check_failure_has_analysis_gaps(&fileless));
    assert_eq!(
        session.check_file_analysis_gaps(),
        vec![("vitest-project-policy".to_owned(), helper)]
    );
}

#[test]
fn application_failure_gaps_union_across_applications_sharing_a_failure() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check/partial-entrypoint");
    let config = crate::config::v2::load_v2_config(&root, Some(&root.join("split.yml"))).unwrap();
    let session = AnalysisSession::disabled();
    session.enable_partial_checks();
    let consumer = "required-entrypoint-reachability";
    let failure = CheckFailure {
        consumer: consumer.into(),
        file: Some(root.join("src/broken.ts")),
        property: None,
        message: "could not be analyzed".into(),
    };
    let files = ["src/broken.ts", "src/entrypoint.ts", "src/valid.ts"].map(|file| root.join(file));
    let unrelated = CheckFailure::new(consumer, "earlier failure");
    session.record_check_failure(unrelated.clone());
    let error = crate::codebase::check_outcome::CheckInputFailure::source(
        root.join("src/broken.ts"),
        "could not be analyzed",
    );
    session
        .capture_application_error(&root, &config, consumer, &files, error.into())
        .unwrap();
    assert!(session.check_failures().contains(&failure));
    assert!(!session.check_failure_has_analysis_gaps(&unrelated));
    assert!(session.check_failure_has_analysis_gaps(&failure));
    assert_eq!(
        session.check_file_analysis_gaps(),
        vec![
            (consumer.to_owned(), root.join("src/entrypoint.ts")),
            (consumer.to_owned(), root.join("src/valid.ts")),
        ]
    );
}
