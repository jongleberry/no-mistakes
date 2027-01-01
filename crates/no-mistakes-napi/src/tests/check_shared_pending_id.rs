// no-mistakes-disable-file test-correspondence: N-API parity test for react-no-shared-pending-id under src/tests/
use super::*;
use serde_json::{json, Value};

#[test]
fn check_json_reports_shared_pending_id_and_matches_batch() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/react-no-shared-pending-id");
    let output = check_json_impl(crate::options::test_json_arg(
        json!({
            "root": fixture.join("fixture"),
            "config": fixture.join("configs/check.yml"),
            "includeSuppressed": true,
        })
        .to_string(),
    ))
    .unwrap();
    let report: Value = serde_json::from_str(&output).unwrap();
    let findings = report["rules"].as_array().unwrap();
    let advisories = report["advisories"].as_array().unwrap();
    let suppressed = report["suppressed"].as_array().unwrap();
    assert_eq!(findings.len(), 5, "{report}");
    assert_eq!(advisories.len(), 1, "{report}");
    assert_eq!(suppressed.len(), 1, "{report}");
    assert_eq!(advisories[0]["target"], "unanalyzable");
    assert_eq!(advisories[0]["file"], "unanalyzable-package-hook.tsx");

    let batch: Value = serde_json::from_str(
        &crate::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
            json!({
                "root": fixture.join("fixture"),
                "config": fixture.join("configs/check.yml"),
                "reports": [{ "type": "check", "includeSuppressed": true }],
            })
            .to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(batch["reports"][0]["result"], report);

    let reported: Value = serde_json::from_str(
        &check_json_impl(crate::options::test_json_arg(
            json!({
                "root": fixture.join("fixture"),
                "config": fixture.join("configs/unanalyzable-report.yml"),
            })
            .to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(reported["rules"].as_array().unwrap().len(), 6, "{reported}");
    assert_eq!(reported["advisories"], json!([]));

    let ignored: Value = serde_json::from_str(
        &check_json_impl(crate::options::test_json_arg(
            json!({
                "root": fixture.join("fixture"),
                "config": fixture.join("configs/unanalyzable-ignore.yml"),
            })
            .to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(ignored["rules"].as_array().unwrap().len(), 5, "{ignored}");
    assert_eq!(ignored["advisories"], json!([]));

    let off: Value = serde_json::from_str(
        &check_json_impl(crate::options::test_json_arg(
            json!({
                "root": fixture.join("fixture"),
                "config": fixture.join("configs/default-off.yml"),
            })
            .to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(off["rules"], json!([]));
    assert_eq!(off["advisories"], json!([]));
}
