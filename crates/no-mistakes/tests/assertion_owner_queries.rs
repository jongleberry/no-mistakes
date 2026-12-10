use super::*;

#[test]
fn assertion_owner_queries_do_not_follow_another_callers_callback() {
    let root = crate::check_json_snapshot::rules_path(
        "coverage-producer-assertion-owner-forwarded",
        "fixture",
        "",
    );
    for (producer, reaches_scenario) in [
        ("runner.mts#forwarded", true),
        ("boundaries.mts#unownedArgument", false),
        ("boundaries.mts#boundAndUnsupplied", true),
        ("boundaries.mts#partialBoundCallback", false),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args([
                "dependencies",
                producer,
                "--relationship",
                "call",
                "--relationship",
                "assertion-owner",
                "--symbols",
                "--format",
                "json",
                "--root",
            ])
            .arg(&root)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let files = report["files"].as_array().unwrap();
        assert_eq!(
            files
                .iter()
                .any(|node| node["file"] == "scenario.mts" && node["symbol"] == "scenario"),
            reaches_scenario,
            "{report}"
        );
        if !reaches_scenario {
            assert!(
                files.iter().any(|node| node["symbol"] == "runStep"),
                "{report}"
            );
        }
    }
}
