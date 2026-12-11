#[test]
fn baseline_ratchet_audit_consumes_composition_exemption() {
    let root = fixture("suppressed-composition");
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "baseline_ratchet_suppressed_composition",
        &[("composition", root, PathBuf::new())],
        &[],
        &[],
    );
    let report = &reports["composition"]["report"];
    assert_eq!(report["rules"], json!([]), "{report}");
    assert_eq!(
        report["baselineRatchet"]["exempted"][0]["exemption"], "Consumer verifies composed SQL.",
        "{report}"
    );
}

#[test]
fn baseline_ratchet_recovers_text_alternatives_for_unproven_member_calls() {
    let root = fixture("unproven-text-alternatives");
    let (status, report) = check(&root, &[]);
    assert_eq!(status, 1, "{report}");
    let pending = report["baselineRatchet"]["new"].as_array().unwrap();
    assert_eq!(pending.len(), 3, "{report}");
    assert_eq!(pending[2]["line"], 12, "{report}");
    assert!(pending.iter().all(|site| site["kind"] == "unproven-query"));
}

#[test]
fn baseline_ratchet_counts_imported_sql_advisory_owner_calls() {
    let root = super::saved_fixture::materialize_path(&fixture("shape-policy-helper-owners"));
    let (status, initial) = check(root.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{initial}");
    let kind = "advisory:postgres-sql-shape-policy";
    assert_eq!(initial["advisories"].as_array().unwrap().len(), 1);
    assert_eq!(
        initial["baselineRatchet"]["counts"][kind]["baselined"], 2,
        "{initial}"
    );

    fs::copy(
        root.path().join("replacement/queries.ts"),
        root.path().join("src/queries.ts"),
    )
    .unwrap();
    let (status, report) = check(root.path(), &[]);
    assert_eq!(status, 1, "{report}");
    assert_eq!(report["advisories"].as_array().unwrap().len(), 1);
    assert_eq!(
        report["baselineRatchet"]["counts"][kind]["new"], 1,
        "{report}"
    );
    assert_eq!(report["baselineRatchet"]["stale"], json!([]), "{report}");
}
