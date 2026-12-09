use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn postgres_spread_executor_escape_check_json_snapshot() {
    let root = rules_path(
        "postgres-lock-written-rows-only",
        "fixture",
        "spread-executor-escape",
    );
    let report = assert_saved_fixture_report(
        "postgres_spread_executor_escape",
        &[("spread_escape", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let advisory = &report["spread_escape"]["report"]["advisories"][0];
    assert_eq!(
        advisory["sourceLine"],
        "await q('SELECT id FROM items WHERE id = 1 FOR UPDATE');"
    );
}
