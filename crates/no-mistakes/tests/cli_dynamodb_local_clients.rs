use std::path::PathBuf;

#[test]
fn dynamodb_local_clients_check_json_snapshot() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/local-clients");
    let repro = base.join("repro");
    let repro_8527 = base.join("repro-8527");
    let wrapped = base.join("wrapped");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "dynamodb_local_clients",
        &[
            ("repro", repro.clone(), repro.join(".no-mistakes.yml")),
            (
                "repro-8527",
                repro_8527.clone(),
                repro_8527.join(".no-mistakes.yml"),
            ),
            ("local-clients", base.clone(), base.join(".no-mistakes.yml")),
            ("wrapped", wrapped.clone(), wrapped.join(".no-mistakes.yml")),
        ],
        &[],
        &[],
    );
    assert_eq!(reports["repro"]["exitCode"], 0);
    assert_eq!(reports["repro"]["report"]["rules"], serde_json::json!([]));
    assert_eq!(reports["repro-8527"]["exitCode"], 0);
    assert_eq!(
        reports["repro-8527"]["report"]["rules"],
        serde_json::json!([])
    );
    assert_eq!(reports["local-clients"]["exitCode"], 1);
    assert_eq!(reports["wrapped"]["exitCode"], 1);
}
