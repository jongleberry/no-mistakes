use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn postgres_identifier_vitest_each() {
    let fixture = |name| rules_path("postgres-no-unbounded-sql-identifier", "fixture", name);
    let literal = fixture("vitest-each");
    let controls = fixture("vitest-each-controls");
    let report = assert_saved_fixture_report(
        "postgres_identifier_vitest_each",
        &[
            ("literal", literal.clone(), literal.join("check.yml")),
            ("controls", controls.clone(), controls.join("check.yml")),
        ],
        &[],
        &[],
    );
    assert_eq!(report["literal"]["report"]["rules"], serde_json::json!([]));
    let mut lines: Vec<_> = report["controls"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect();
    lines.sort_unstable();
    assert_eq!(lines, [9, 14, 17, 22]);
}

#[test]
fn postgres_shared_each() {
    let root = rules_path(
        "postgres-no-unbounded-sql-identifier",
        "fixture",
        "shared-each",
    );
    assert_saved_fixture_report(
        "postgres_shared_each",
        &[("shared", root.clone(), root.join("check.yml"))],
        &[],
        &[],
    );
}
