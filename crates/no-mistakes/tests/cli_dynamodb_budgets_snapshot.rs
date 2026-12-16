use std::path::PathBuf;

#[test]
fn dynamodb_access_budgets_check_json_snapshot() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-budgets/fixture");
    let cost = base.join("cost-amplification");
    let capacity = base.join("capacity-and-source");
    let sanitize = base.join("sanitization-reject");
    let faults_pass = base.join("faults-pass");
    let faults_fail = base.join("faults-fail");

    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "dynamodb_access_budgets",
        &[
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

    assert_eq!(reports["cost-amplification"]["exitCode"], 1);
    assert_eq!(reports["capacity-and-source"]["exitCode"], 1);
    assert_eq!(reports["sanitization-reject"]["exitCode"], 1);
    assert_eq!(reports["faults-fail"]["exitCode"], 1);
    assert_eq!(reports["faults-pass"]["exitCode"], 0);
}
