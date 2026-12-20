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
        &[
            (
                "single_inventory",
                root.clone(),
                root.join(".no-mistakes.yml"),
            ),
            (
                "narrow_inventory",
                root.clone(),
                root.join("narrow inventory.yml"),
            ),
            ("no_inventory", root.clone(), root.join("no-inventory.yml")),
            (
                "multiple_inventory",
                root.clone(),
                root.join("multiple-inventory.yml"),
            ),
        ],
        &[],
        &[],
    );
    for case in [
        "single_inventory",
        "narrow_inventory",
        "no_inventory",
        "multiple_inventory",
    ] {
        let advisories = report[case]["report"]["advisories"].as_array().unwrap();
        assert_eq!(advisories.len(), 12, "{case}: {report}");
        assert!(advisories.iter().all(|advisory| {
            advisory["rule"] == "postgres-lock-written-rows-only"
                && advisory["target"] == "unanalyzable"
                && advisory["file"] == "locks.mts"
        }));
    }
}
