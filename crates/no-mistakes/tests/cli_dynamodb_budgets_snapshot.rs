use std::path::PathBuf;

#[test]
fn dynamodb_access_budgets_check_json_snapshot() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-budgets/fixture");
    let followups = base.join("followups");
    let scope = base.join("project-scope");
    let cost = base.join("cost-amplification");
    let capacity = base.join("capacity-and-source");
    let sanitize = base.join("sanitization-reject");
    let faults_pass = base.join("faults-pass");
    let faults_fail = base.join("faults-fail");

    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "dynamodb_access_budgets",
        &[
            (
                "duplicate",
                base.join("duplicate"),
                base.join("duplicate/.no-mistakes.yml"),
            ),
            (
                "empty-report",
                base.join("empty-report"),
                base.join("empty-report/.no-mistakes.yml"),
            ),
            (
                "suppressed-input",
                base.join("suppressed-input"),
                base.join("suppressed-input/.no-mistakes.yml"),
            ),
            (
                "partial-input",
                base.join("partial-input"),
                base.join("partial-input/.no-mistakes.yml"),
            ),
            (
                "absent-scenario",
                base.join("absent-scenario"),
                base.join("absent-scenario/.no-mistakes.yml"),
            ),
            (
                "unmatched",
                base.join("unmatched"),
                base.join("unmatched/.no-mistakes.yml"),
            ),
            (
                "missing-source",
                base.join("missing-source"),
                base.join("missing-source/.no-mistakes.yml"),
            ),
            (
                "incomplete",
                followups.clone(),
                followups.join("incomplete.yml"),
            ),
            (
                "advisory",
                followups.clone(),
                followups.join("advisory.yml"),
            ),
            ("empty", followups.clone(), followups.join("empty.yml")),
            ("included", scope.clone(), scope.join("project-include.yml")),
            ("excluded", scope.clone(), scope.join("project-exclude.yml")),
            (
                "cost-amplification",
                cost.clone(),
                cost.join(".no-mistakes.yml"),
            ),
            (
                "capacity-and-source",
                capacity.clone(),
                capacity.join(".no-mistakes.yml"),
            ),
            (
                "sanitization-reject",
                sanitize.clone(),
                sanitize.join(".no-mistakes.yml"),
            ),
            (
                "faults-pass",
                faults_pass.clone(),
                faults_pass.join(".no-mistakes.yml"),
            ),
            (
                "faults-fail",
                faults_fail.clone(),
                faults_fail.join(".no-mistakes.yml"),
            ),
        ],
        &[],
        &[],
    );

    assert_eq!(reports["duplicate"]["exitCode"], 2);
    assert_eq!(reports["empty-report"]["exitCode"], 1);
    assert_eq!(reports["advisory"]["exitCode"], 0);
    assert_eq!(reports["cost-amplification"]["exitCode"], 1);
    assert_eq!(reports["capacity-and-source"]["exitCode"], 1);
    assert_eq!(reports["sanitization-reject"]["exitCode"], 1);
    assert_eq!(reports["faults-fail"]["exitCode"], 1);
    assert_eq!(reports["faults-pass"]["exitCode"], 0);
}

#[test]
fn standalone_empty_metrics_retain_the_first_source() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-budgets/fixture/empty-report");
    for (paths, config, file) in [
        (vec!["first.json"], "budget.yml", "first.json"),
        (vec!["second.yml", "first.json"], "budget.yml", "second.yml"),
        (vec![], "inline.yml", "<inline-options>"),
    ] {
        let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
        command
            .args(["dynamodb", "budgets", "--root"])
            .arg(&root)
            .args(["--format", "json", "--budget-config", config]);
        for path in paths {
            command.args(["--metrics", path]);
        }
        let output = command.output().unwrap();
        assert_eq!(output.status.code(), Some(1));
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["violations"].as_array().unwrap().len(), 1);
        assert_eq!(report["violations"][0]["file"], file);
        assert_eq!(report["violations"][0]["target"], "missing-fault-scenario");
    }
}
