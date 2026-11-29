use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn postgres_rust_sqlx_check_json_snapshot() {
    let root = rules_path("postgres-no-offset", "fixture", "rust-sqlx");
    let report = assert_saved_fixture_report(
        "postgres_rust_sqlx",
        &[("rust_sqlx", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let findings = report["rust_sqlx"]["report"]["rules"].as_array().unwrap();
    let mut locations = findings
        .iter()
        .map(|finding| {
            (
                finding["rule"].as_str().unwrap(),
                finding["file"].as_str().unwrap(),
                finding["line"].as_u64().unwrap(),
            )
        })
        .collect::<Vec<_>>();
    locations.sort_unstable_by_key(|(_, _, line)| *line);
    assert_eq!(
        locations,
        [
            ("postgres-explicit-columns", "src/queries.rs", 3),
            ("postgres-bounded-statements", "src/queries.rs", 4),
            ("postgres-no-offset", "src/queries.rs", 5),
            (
                "postgres-no-transformed-uuid-predicates",
                "src/queries.rs",
                14
            ),
            ("postgres-no-offset", "src/queries.rs", 19),
        ]
    );
    let advisories = report["rust_sqlx"]["report"]["advisories"]
        .as_array()
        .unwrap();
    let incomplete = report["rust_sqlx"]["report"]["incomplete"]
        .as_array()
        .unwrap();
    assert!(incomplete.iter().any(|entry| {
        entry["consumer"] == "postgres-no-offset" && entry["file"] == "src/invalid.rs"
    }));
    assert_eq!(advisories.len(), 1);
    assert_eq!(advisories[0]["rule"], "postgres-no-offset");
    assert_eq!(advisories[0]["line"], 10);
}
