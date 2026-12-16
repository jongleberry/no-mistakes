use std::path::PathBuf;

#[test]
fn dynamodb_access_safety_check_json_snapshot() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety");
    let ts_fail = base.join("fixture/ts-fail");
    let ts_pass = base.join("fixture/ts-pass");
    let rust_fail = base.join("fixture/rust-fail");
    let rust_pass = base.join("fixture/rust-pass");
    let configs = base.join("configs");
    let mutations = base.join("fixture/response-mutations");
    let loops = base.join("fixture/loop-scope");
    let proof = base.join("fixture/retry-proof");

    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "dynamodb_access_safety",
        &[
            (
                "response-mutations",
                mutations.clone(),
                mutations.join(".no-mistakes.yml"),
            ),
            ("loop-scope", loops.clone(), loops.join(".no-mistakes.yml")),
            ("retry-proof", proof.clone(), proof.join(".no-mistakes.yml")),
            ("ts-fail", ts_fail.clone(), ts_fail.join(".no-mistakes.yml")),
            ("ts-pass", ts_pass.clone(), ts_pass.join(".no-mistakes.yml")),
            (
                "rust-fail",
                rust_fail.clone(),
                rust_fail.join(".no-mistakes.yml"),
            ),
            (
                "rust-pass",
                rust_pass.clone(),
                rust_pass.join(".no-mistakes.yml"),
            ),
            (
                "warnings-ignore",
                ts_fail.clone(),
                configs.join("warnings-ignore.yml"),
            ),
            (
                "warnings-report",
                ts_fail,
                configs.join("warnings-report.yml"),
            ),
            ("unused-allow", ts_pass, configs.join("unused-allow.yml")),
        ],
        &[],
        &[],
    );

    assert_eq!(reports["loop-scope"]["exitCode"], 1);
    assert_eq!(reports["ts-fail"]["exitCode"], 1);
    assert_eq!(reports["rust-fail"]["exitCode"], 1);
    assert_eq!(reports["warnings-report"]["exitCode"], 1);
    assert_eq!(reports["unused-allow"]["exitCode"], 1);
    assert_eq!(reports["ts-pass"]["exitCode"], 0);
    assert_eq!(reports["rust-pass"]["exitCode"], 0);
}
