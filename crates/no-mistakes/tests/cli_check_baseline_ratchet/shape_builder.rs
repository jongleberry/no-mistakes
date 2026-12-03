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
    assert_eq!(report["rules"].as_array().unwrap().len(), 1, "{report}");
    assert_eq!(report["rules"][0]["rule"], "postgres-sql-shape-policy");
    assert_eq!(report["rules"][0]["line"], 4);
    assert_eq!(
        report["baselineRatchet"]["counts"]["unanalyzable"]["new"],
        json!(1)
    );
    assert_eq!(reports["ignore"]["report"]["rules"], json!([]));
}
