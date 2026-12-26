use std::path::PathBuf;
use std::process::Command;

#[test]
fn cli_deadline_evidence_is_opt_in_and_preserves_ordinary_report() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/integration-tests/declared-deadlines/fixture");
    let run = |evidence: bool| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
        command.args(["check", "--root"]).arg(&root).arg("--json");
        if evidence {
            command.arg("--include-runner-config-deadlines");
        }
        let output = command.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };
    let baseline = run(false);
    let mut evidence = run(true);
    let runners = evidence
        .as_object_mut()
        .unwrap()
        .remove("runnerConfigDeadlines")
        .unwrap();
    assert_eq!(evidence, baseline);
    assert_eq!(runners.as_array().unwrap().len(), 2);
    assert!(runners
        .as_array()
        .unwrap()
        .iter()
        .all(|runner| runner["status"] == "prepared"));
}

/// An unread `include` leaves one project, so its declared deadlines stay known.
#[test]
fn cli_deadline_evidence_keeps_the_deadlines_of_an_unread_vitest_config() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/vitest-config-owners");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--json", "--include-runner-config-deadlines"])
        .args(["--config", "forms/include.yml", "--root"])
        .arg(&root)
        .output()
        .unwrap();
    let report = serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap();
    let runners = report["runnerConfigDeadlines"].as_array().unwrap();
    let vitest = runners
        .iter()
        .find(|runner| runner["framework"] == "vitest")
        .unwrap();
    let projects = vitest["configs"][0]["projects"].as_array().unwrap();
    assert_eq!(projects.len(), 1, "{projects:#?}");
    assert_eq!(projects[0]["case"]["milliseconds"], 10_000.0);
    assert_eq!(projects[0]["hook"]["milliseconds"], 5_000.0);
}
