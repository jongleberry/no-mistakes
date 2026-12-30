use std::sync::Arc;

#[test]
fn applications_and_barrel_exports_share_inventory_parse_graph_and_incomplete_scan() {
    crate::tests::ensure_installed();
    let source = super::tests::fixture("work-count");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    let output = {
        let _guard = no_mistakes_core::diagnostics::InvocationGuard::install(Arc::clone(&observer));
        no_mistakes_core::test_support::check_json(serde_json::json!({ "root": root }).to_string())
            .unwrap()
    };
    let report: serde_json::Value = serde_json::from_str(&output).unwrap();
    // Both applications must retain all eight definite findings despite the
    // unrelated computed import; distinct messages keep the applications visible.
    let findings = report["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 16, "{report}");
    assert!(
        findings.iter().all(|row| row["rule"] == super::RULE_ID),
        "{report}"
    );
    assert!(report["advisories"].as_array().unwrap().is_empty());
    let work = observer.snapshot().work;
    assert_eq!(work.get("parse.files"), Some(&4), "{work:#?}");
    assert_eq!(work.get("parse.files_after_extract"), Some(&4), "{work:#?}");
    assert_eq!(work.get("graph.builds"), Some(&1), "{work:#?}");
    assert_eq!(
        work.get("production_exports.incomplete_scans"),
        Some(&1),
        "the universe scan belongs to the request, not each export or application: {work:#?}"
    );
}
