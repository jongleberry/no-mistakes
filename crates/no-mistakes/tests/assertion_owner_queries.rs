use super::*;
use std::path::Path;

fn forwarded_fixture() -> PathBuf {
    crate::check_json_snapshot::rules_path(
        "coverage-producer-assertion-owner-forwarded",
        "fixture",
        "",
    )
}

fn dependency_report(root: &Path, producer: &str, relationships: &[&str]) -> serde_json::Value {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["dependencies", producer])
        .args(
            relationships
                .iter()
                .flat_map(|&relationship| ["--relationship", relationship]),
        )
        .args(["--symbols", "--format", "json", "--root"])
        .arg(root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn assertion_owner_queries_do_not_follow_another_callers_callback() {
    let root = forwarded_fixture();
    for (producer, reaches_scenario) in [
        ("runner.mts#forwarded", true),
        ("boundaries.mts#unownedArgument", false),
        ("boundaries.mts#boundAndUnsupplied", true),
        ("boundaries.mts#partialBoundCallback", false),
    ] {
        let report = dependency_report(&root, producer, &["call", "assertion-owner"]);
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

#[test]
fn assertion_owner_queries_require_an_executed_callback() {
    let root = forwarded_fixture();
    for (producer, runner) in [
        ("boundaries.mts#dormantTable", "dormantRunner"),
        ("boundaries.mts#unreachableTable", "unreachableRunner"),
    ] {
        let report = dependency_report(&root, producer, &["assertion-owner"]);
        let files = report["files"].as_array().unwrap();
        assert!(
            files.iter().any(|node| node["symbol"] == runner),
            "{report}"
        );
        assert!(
            files.iter().all(|node| node["symbol"] != "scenario"),
            "{report}"
        );
    }
    let report = dependency_report(
        &root,
        "boundaries.mts#unreachableEntry",
        &["assertion-owner"],
    );
    assert_eq!(report["files"], serde_json::json!([]), "{report}");
}

#[test]
fn assertion_owner_queries_do_not_credit_conditional_parameter_initializers() {
    let root = forwarded_fixture();
    for producer in [
        "explicitInitializerOverride",
        "omittedInitializer",
        "explicitRestInitializerOverride",
        "explicitComputedInitializerOverride",
        "uninvokedComputedDefault",
    ] {
        let producer = format!("boundaries.mts#{producer}");
        let report = dependency_report(&root, &producer, &["assertion-owner"]);
        assert_eq!(report["files"], serde_json::json!([]), "{report}");
    }
    let report = dependency_report(
        &root,
        "boundaries.mts#evaluatedComputedKey",
        &["assertion-owner"],
    );
    assert!(
        report["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|node| node["symbol"] == "computedKeyProof"),
        "{report}"
    );
}
