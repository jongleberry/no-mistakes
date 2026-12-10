use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn postgres_catalog_counts_check_json_snapshot() {
    let root = rules_path("postgres-catalog-counts", "fixture", "");
    let report = assert_saved_fixture_report(
        "postgres_catalog_counts",
        &[
            ("ratchet", root.clone(), root.join(".no-mistakes.yml")),
            ("excluded", root.clone(), root.join("catalog-excluded.yml")),
            ("mixed-case", root.clone(), root.join("mixed-case.yml")),
            (
                "retired-shape",
                root.clone(),
                root.join("retired-shape.yml"),
            ),
        ],
        &[],
        &[],
    );
    assert_eq!(report["ratchet"]["exitCode"], 1);
    assert_eq!(report["excluded"]["exitCode"], 0);
    assert_eq!(report["mixed-case"]["exitCode"], 1);
    let retired_shape = &report["retired-shape"];
    assert_eq!(retired_shape["exitCode"], 1);
    let stale = retired_shape["report"]["rules"].as_array().unwrap();
    assert_eq!(stale.len(), 1);
    assert_eq!(stale[0]["target"], "retiredShape");
    let rules = report["ratchet"]["report"]["rules"].as_array().unwrap();
    let mut counts: Vec<_> = rules
        .iter()
        .map(|row| row["target"].as_str().unwrap())
        .collect();
    counts.sort_unstable();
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
        "absolute-baseline",
        "baseline-directory",
        "baseline-type",
        "baseline-syntax",
        "invalid-shape-type",
        "ordering-catalog",
        "invalid-columns",
        "duplicate-shapes",
        "invalid-pattern",
        "invalid-exclude",
        "missing-sql-include",
        "missing-catalog-path",
        "invalid-sql-include",
    ]
    .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    assert_saved_fixture_report("postgres_catalog_counts_invalid_inputs", &cases, &[], &[]);
}

#[test]
fn sql_and_trigger_body_catalog_counts_check_json_snapshot() {
    let root = rules_path("postgres-catalog-counts", "fixture", "sql-triggers");
    let report = assert_saved_fixture_report(
        "postgres_catalog_counts_sql_and_triggers",
        &[
            ("counts", root.clone(), root.join(".no-mistakes.yml")),
            ("schemaless", root.clone(), root.join("schemaless.yml")),
            ("catalog-only", root.clone(), root.join("catalog-only.yml")),
        ],
        &[],
        &[],
    );
    let scoped = report["catalog-only"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(scoped.len(), 1);
    assert_eq!(scoped[0]["target"], "sqlInclude");
    assert_eq!(scoped[0]["file"], "catalog-only.yml");
    let qualified = report["schemaless"]["report"]["rules"].as_array().unwrap();
    assert_eq!(qualified.len(), 1);
    assert_eq!(qualified[0]["target"], "crossWrites");
    assert!(qualified[0]["message"]
        .as_str()
        .unwrap()
        .ends_with("audit_update(), cross_merge()"));
    let findings = report["counts"]["report"]["rules"].as_array().unwrap();
    let mut shapes: Vec<_> = findings
        .iter()
        .map(|finding| finding["target"].as_str().unwrap())
        .collect();
    shapes.sort_unstable();
    assert_eq!(
        shapes,
        [
            "crossWrites",
            "distinct",
            "lateral",
            "materialized",
            "recursion",
            "rowLocks",
            "unknown"
        ]
    );
}

#[test]
fn postgres_catalog_counts_reports_incomplete_trigger_analysis() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/catalog")
        .canonicalize()
        .unwrap();
    let report = assert_saved_fixture_report(
        "postgres_catalog_counts_incomplete_trigger",
        &[(
            "invalid-target",
            root.clone(),
            root.join("trigger-invalid-merge-config.yml"),
        )],
        &[],
        &[],
    );
    let incomplete = report["invalid-target"]["report"]["incomplete"]
        .as_array()
        .unwrap();
    assert_eq!(incomplete.len(), 1);
    assert_eq!(incomplete[0]["consumer"], "postgres-catalog-counts");
}
