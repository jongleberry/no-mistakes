use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn postgres_catalog_counts_check_json_snapshot() {
    let root = rules_path("postgres-catalog-counts", "fixture", "");
    let report = assert_saved_fixture_report(
        "postgres_catalog_counts",
        &[("ratchet", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    assert_eq!(report["ratchet"]["exitCode"], 1);
    let rules = report["ratchet"]["report"]["rules"].as_array().unwrap();
    let counts: Vec<_> = rules
        .iter()
        .map(|row| row["target"].as_str().unwrap())
        .collect();
    assert_eq!(
        counts,
        ["cursors", "extraIndexes", "indexes", "leases", "triggers"]
    );
}

#[test]
fn postgres_catalog_counts_invalid_inputs_match_snapshot() {
    let root = rules_path("postgres-catalog-counts", "fixture", "");
    let cases = [
        "duplicate-keys",
        "missing-baseline",
        "outside-baseline",
        "invalid-columns",
        "duplicate-shapes",
        "invalid-pattern",
        "invalid-exclude",
    ]
    .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    assert_saved_fixture_report("postgres_catalog_counts_invalid_inputs", &cases, &[], &[]);
}
