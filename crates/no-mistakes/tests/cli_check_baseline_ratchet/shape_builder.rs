use super::{fixture, json, PathBuf};

#[test]
fn standalone_builder_parse_failure_survives_shared_baseline() {
    let root = fixture("shape-builder");
    let reports = super::super::check_json_snapshot::assert_saved_fixture_report(
        "baseline_ratchet_shape_builder",
        &[
            ("ratchet", root.clone(), PathBuf::new()),
            ("ignore", root.clone(), root.join("ignore.yml")),
        ],
        &[],
        &[],
    );
    let report = &reports["ratchet"]["report"];
    assert_eq!(report["rules"].as_array().unwrap().len(), 2, "{report}");
    for line in [4, 10] {
        assert!(
            report["rules"].as_array().unwrap().iter().any(|finding| {
                finding["rule"] == "postgres-sql-shape-policy" && finding["line"] == line
            }),
            "{report}"
        );
    }
    assert_eq!(
        report["baselineRatchet"]["counts"]["unanalyzable"]["new"],
        json!(1)
    );
    assert_eq!(reports["ignore"]["report"]["rules"], json!([]));
}
