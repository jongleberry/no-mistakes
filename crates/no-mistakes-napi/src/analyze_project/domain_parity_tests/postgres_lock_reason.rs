#[test]
fn prepared_lock_reason_check_matches_standalone() {
    let (standalone, aggregate) = lock_reason_reports("advisory");
    assert!(standalone["rules"].as_array().unwrap().is_empty());
    let advisories = standalone["advisories"].as_array().unwrap();
    assert!(!advisories.is_empty());
    assert!(advisories
        .iter()
        .all(|item| item["rule"] == "postgres-lock-reason"));
    assert_eq!(aggregate, standalone);
}

#[test]
fn lock_reason_check_respects_function_scopes() {
    for (fixture, expected_lines) in [
        ("callback-semicolons", &[14][..]),
        ("callback-reason-scope", &[4, 9][..]),
        ("concise-arrow-reasons", &[9, 14][..]),
        ("nested-arrow-declarations", &[6, 14, 18][..]),
        ("standalone-arrow-scope", &[4][..]),
        ("standalone-arrow-claims", &[14][..]),
        ("standalone-arrow-outside", &[5, 22, 23][..]),
    ] {
        let (standalone, aggregate) = lock_reason_reports(fixture);
        let findings = standalone["rules"].as_array().unwrap();
        assert_eq!(findings.len(), expected_lines.len(), "{findings:?}");
        for (finding, line) in findings.iter().zip(expected_lines) {
            assert_eq!(finding["rule"], "postgres-lock-reason");
            assert_eq!(finding["line"], *line);
        }
        assert_eq!(aggregate, standalone);
    }
}

#[test]
fn lock_reason_reads_exported_fragment_outside_rule_paths() {
    let (standalone, aggregate) = lock_reason_reports("exported-fragment-scope");
    let findings = standalone["rules"].as_array().unwrap();
    let mut lines = findings
        .iter()
        .map(|finding| {
            assert_eq!(finding["rule"], "postgres-lock-reason");
            assert_eq!(finding["file"], "src/run.mts");
            assert_eq!(finding["target"], "for-share");
            finding["line"].as_u64().unwrap()
        })
        .collect::<Vec<_>>();
    lines.sort_unstable();
    assert_eq!(lines, [6], "{findings:?}");
    assert_eq!(aggregate, standalone);
}

fn lock_reason_reports(fixture: &str) -> (serde_json::Value, serde_json::Value) {
    let root = repo_fixture(&[
        "test-cases",
        "rules",
        "postgres-lock-reason",
        "fixture",
        fixture,
    ]);
    let standalone = parse_json(
        crate::check_json_impl(crate::options::test_json_arg(json!({
            "root": root, "config": ".no-mistakes.yml"
        })))
        .unwrap(),
    );
    let aggregate = parse_json(
        analyze_project_json_impl(crate::options::test_json_arg(json!({
            "root": root, "config": ".no-mistakes.yml", "reports": [{ "type": "check" }]
        })))
        .unwrap(),
    );
    (standalone, aggregate["reports"][0]["result"].clone())
}
