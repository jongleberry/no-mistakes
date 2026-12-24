use std::path::PathBuf;

#[path = "cli_dynamodb_page_counter.rs"]
mod cli_dynamodb_page_counter;

#[test]
fn dynamodb_rust_static_clients_check_json_snapshot() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/rust-static-clients");
    let repro = base.join("repro-8614");
    let callers = base.join("../wrapper-callers");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "dynamodb_rust_static_clients",
        &[
            ("repro-8614", repro.clone(), repro.join(".no-mistakes.yml")),
            (
                "static-clients",
                base.clone(),
                base.join(".no-mistakes.yml"),
            ),
            ("include-exclude", base.clone(), base.join("scoped.yml")),
            (
                "typescript-only",
                base.clone(),
                base.join("typescript-only.yml"),
            ),
            (
                "wrapper-callers",
                callers.clone(),
                callers.join(".no-mistakes.yml"),
            ),
        ],
        &[],
        &[],
    );
    // Only the unkeyed Scan is left: all four keyed reads resolve.
    assert_eq!(reports["repro-8614"]["exitCode"], 1);
    let rules = reports["repro-8614"]["report"]["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 1, "{rules:?}");
    assert_eq!(rules[0]["line"], 11);
    assert_eq!(rules[0]["target"], "scan");
    assert_eq!(reports["typescript-only"]["exitCode"], 0);
}
