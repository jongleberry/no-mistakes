use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn postgres_unresolved_inputs_full_list_check_json_snapshot() {
    let root = rules_path(
        "postgres-lock-written-rows-only",
        "fixture",
        "unresolved-inputs-full-list",
    );
    let report = assert_saved_fixture_report(
        "postgres_lock_written_rows_unresolved_inputs_full_list",
        &[(
            "unresolved_inputs",
            root.clone(),
            root.join(".no-mistakes.yml"),
        )],
        &[],
        &[],
    );
    let advisories = report["unresolved_inputs"]["report"]["advisories"]
        .as_array()
        .unwrap();
    assert_eq!(advisories.len(), 12, "{report}");
    assert!(advisories.iter().all(|advisory| {
        advisory["rule"] == "postgres-lock-written-rows-only"
            && advisory["target"] == "unanalyzable"
            && advisory["file"] == "locks.mts"
    }));
}
