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
        "unknown-option",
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
            (
                "embedded-only",
                root.clone(),
                root.join("embedded-only.yml"),
            ),
            (
                "embedded-ignore",
                root.clone(),
                root.join("embedded-ignore.yml"),
            ),
            (
                "embedded-project",
                root.clone(),
                root.join("embedded-project.yml"),
            ),
            (
                "embedded-scoped",
                root.clone(),
                root.join("embedded-scoped.yml"),
            ),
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
            "unanalyzable",
            "union",
            "unknown"
        ]
    );
    let materialized = findings
        .iter()
        .find(|finding| finding["target"] == "materialized")
        .unwrap();
    let message = materialized["message"].as_str().unwrap();
    assert!(message.contains("queries/jobs.sql:1#1"));
    assert!(message.contains("src/embedded.ts:8#1"));
    let unresolvable = findings
        .iter()
        .find(|finding| finding["target"] == "unanalyzable")
        .unwrap();
    assert_eq!(unresolvable["file"], "src/embedded.ts");
    assert_eq!(unresolvable["line"], 38);
    let ignored = &report["embedded-ignore"];
    assert_eq!(ignored["exitCode"], 0);
    assert!(ignored["report"]["rules"].as_array().unwrap().is_empty());
    let project = &report["embedded-project"];
    assert_eq!(project["exitCode"], 1);
    let project_materialized = project["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|finding| finding["target"] == "embeddedMaterialized")
        .unwrap();
    let project_message = project_materialized["message"].as_str().unwrap();
    assert!(project_message.contains("queries/jobs.sql:1#1"));
    assert!(project_message.contains("src/embedded.ts:8#1"));
}

#[test]
fn postgres_catalog_counts_embedded_advise_match_snapshot() {
    let root = rules_path("postgres-catalog-counts", "fixture", "sql-triggers");
    let report = assert_saved_fixture_report(
        "postgres_catalog_counts_embedded_advise",
        &[("advise", root.clone(), root.join("embedded-advise.yml"))],
        &[],
        &["--include-sql-verdicts"],
    );
    let advise = &report["advise"];
    assert_eq!(advise["exitCode"], 0);
    assert_eq!(advise["report"]["rules"].as_array().unwrap().len(), 0);
    let verdicts = advise["report"]["sqlVerdicts"].as_array().unwrap();
    assert_eq!(verdicts.len(), 1);
    assert_eq!(verdicts[0]["rule"], "postgres-catalog-counts");
    assert_eq!(verdicts[0]["status"], "abstain");
    assert_eq!(verdicts[0]["advisory"], true);
    assert_eq!(verdicts[0]["application"]["index"], 0);
}

#[test]
fn postgres_catalog_counts_embedded_advise_without_verdicts_match_snapshot() {
    let root = rules_path("postgres-catalog-counts", "fixture", "sql-triggers");
    let report = assert_saved_fixture_report(
        "postgres_catalog_counts_embedded_advise_without_verdicts",
        &[("advise", root.clone(), root.join("embedded-advise.yml"))],
        &[],
        &[],
    );
    let advise = &report["advise"];
    assert_eq!(advise["exitCode"], 0);
    assert_eq!(advise["report"]["rules"].as_array().unwrap().len(), 0);
    assert_eq!(advise["report"]["advisories"].as_array().unwrap().len(), 1);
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

#[test]
fn postgres_catalog_counts_embedded_occurrences_check_json_snapshot() {
    let root = rules_path("postgres-catalog-counts", "embedded", "");
    let cases = ["counts", "fail", "advise", "ignore", "repeated", "optional"]
        .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    let report = assert_saved_fixture_report(
        "postgres_catalog_counts_embedded_occurrences",
        &cases,
        &[],
        &[],
    );
    assert_eq!(report["counts"]["exitCode"], 1);
    assert_eq!(report["repeated"]["exitCode"], 1);
    assert_eq!(report["optional"]["exitCode"], 0);
    assert_eq!(report["fail"]["exitCode"], 1);
    assert_eq!(report["advise"]["exitCode"], 0);
    assert_eq!(report["ignore"]["exitCode"], 0);
}

#[test]
fn orchard_check_json_snapshot() {
    let root = rules_path("postgres-catalog-counts", "orchard", "");
    assert_saved_fixture_report(
        "orchard",
        &[("queries", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
}

#[test]
fn catalog_selection_check_json_snapshot() {
    let root = rules_path("postgres-catalog-counts", "selection", "");
    let report = assert_saved_fixture_report(
        "catalog_selection",
        &[("catalog", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[
            "--only",
            "requires:schemaCatalogPath",
            "--include-sql-verdicts",
        ],
    );
    let catalog = &report["catalog"]["report"];
    assert_eq!(catalog["rules"].as_array().unwrap().len(), 2);
    assert_eq!(catalog["sqlVerdicts"].as_array().unwrap().len(), 1);
}

#[test]
fn catalog_importer_views_check_json_snapshot() {
    let root = rules_path("postgres-catalog-counts", "selection", "");
    let report = assert_saved_fixture_report(
        "catalog_importer_views",
        &["graph", "playwright"].map(|case| (case, root.clone(), root.join(format!("{case}.yml")))),
        &[],
        &["--include-sql-verdicts"],
    );
    let graph = &report["graph"]["report"];
    assert_eq!(graph["rules"].as_array().unwrap().len(), 2);
    for field in ["rules", "advisories", "sqlVerdicts"] {
        assert_eq!(graph[field], report["playwright"]["report"][field]);
    }
}

#[test]
fn catalog_supplemental_check_json_snapshot() {
    let root = rules_path("postgres-catalog-counts", "supplemental", "");
    let report = assert_saved_fixture_report(
        "catalog_supplemental",
        &[("mixed", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &["--include-sql-verdicts"],
    );
    assert_eq!(
        report["mixed"]["report"]["rules"].as_array().unwrap().len(),
        11
    );
}

#[test]
fn catalog_literal_selection_check_json_snapshot() {
    for kind in ["type", "query", "filter", "find"] {
        let root = rules_path("postgres-catalog-counts", &format!("{kind}-selection"), "");
        let report = assert_saved_fixture_report(
            &format!("catalog_{kind}_selection"),
            &[".no-mistakes", "graph", "playwright"]
                .map(|case| (case, root.clone(), root.join(format!("{case}.yml")))),
            &[],
            &["--include-sql-verdicts"],
        );
        let alone = &report[".no-mistakes"]["report"];
        assert_eq!(alone["rules"].as_array().unwrap().len(), 1, "{kind}");
        assert_eq!(alone["sqlVerdicts"].as_array().unwrap().len(), 1, "{kind}");
        for field in ["rules", "advisories", "sqlVerdicts"] {
            for case in ["graph", "playwright"] {
                assert_eq!(alone[field], report[case]["report"][field], "{kind} {case}");
            }
        }
    }
}

#[test]
fn postgres_catalog_counts_moved_statements_check_json_snapshot() {
    let root = rules_path("postgres-catalog-counts", "moved", "");
    let cases = [
        "added",
        "added-hashed",
        "both",
        "do-block-hashed",
        "duplicate-hashed",
        "duplicate-old",
        "edited-falling",
        "edited-rising",
        "equal",
        "equal-hashed",
        "exclude-hash",
        "inserted",
        "inserted-hashed",
        "mixed",
        "mixed-hashes",
        "mixed-identical",
        "new-file",
        "relocated-hashed",
        "relocated-old",
        "removed",
        "removed-hashed",
        "shifted",
        "shifted-hashed",
        "unclear",
    ]
    .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    let report = assert_saved_fixture_report("postgres_catalog_counts_moved", &cases, &[], &[]);
    let place = |case: &str| {
        let findings = report[case]["report"]["rules"].as_array().unwrap();
        assert_eq!(findings.len(), 1, "{case}");
        let file = findings[0]["file"].as_str().unwrap().to_owned();
        (file, findings[0]["line"].as_u64().unwrap())
    };
    let message = |case: &str| {
        report[case]["report"]["rules"][0]["message"]
            .as_str()
            .unwrap()
    };
    assert_eq!(place("added"), ("queries/report.sql".into(), 3));
    assert_eq!(place("added-hashed"), ("queries/report.sql".into(), 3));
    assert_eq!(place("both"), ("queries/report.sql".into(), 1));
    assert_eq!(place("do-block-hashed"), ("queries/do-block.sql".into(), 5));
    assert!(
        message("do-block-hashed").contains("added objects: queries/do-block.sql:5#2@6d41a72e3eb7")
    );
    assert!(!message("do-block-hashed").contains("1d1d8d8ba494"));
    assert_eq!(place("duplicate-old"), ("queries/duplicate.sql".into(), 3));
    assert_eq!(
        place("duplicate-hashed"),
        ("queries/duplicate.sql".into(), 3)
    );
    assert_eq!(place("edited-falling"), ("schema.json".into(), 1));
    assert!(message("edited-falling").contains("fell from 2 to 1"));
    assert!(!message("edited-falling").contains("removed objects"));
    assert_eq!(place("edited-rising"), ("queries/edited.sql".into(), 2));
    assert!(message("edited-rising").contains("rose from 1 to 2"));
    assert!(!message("edited-rising").contains("added objects"));
    assert_eq!(place("inserted"), ("queries/insert.sql".into(), 7));
    assert_eq!(place("inserted-hashed"), ("queries/insert.sql".into(), 3));
    assert_eq!(place("mixed"), ("queries/middle.sql".into(), 9));
    assert_eq!(place("mixed-hashes"), ("queries/insert.sql".into(), 5));
    assert_eq!(
        place("mixed-identical"),
        ("queries/mixed-identical.sql".into(), 2)
    );
    assert!(message("mixed-identical")
        .contains("not in the baseline: queries/mixed-identical.sql:2#2@"));
    assert_eq!(place("new-file"), ("queries/report.sql".into(), 1));
    assert_eq!(place("relocated-old"), ("queries/relocated.sql".into(), 3));
    assert_eq!(
        place("relocated-hashed"),
        ("queries/relocated.sql".into(), 3)
    );
    assert_eq!(place("removed"), ("schema.json".into(), 1));
    assert_eq!(place("removed-hashed"), ("schema.json".into(), 1));
    assert_eq!(place("shifted"), ("queries/shifted.sql".into(), 7));
    assert_eq!(place("shifted-hashed"), ("queries/shifted.sql".into(), 5));
    assert_eq!(place("unclear"), ("queries/middle.sql".into(), 9));
    assert_eq!(report["equal"]["exitCode"], 0);
    assert_eq!(report["equal-hashed"]["exitCode"], 0);
    assert_eq!(report["exclude-hash"]["exitCode"], 0);
}

#[test]
fn postgres_catalog_counts_void_helpers() {
    let root = rules_path("postgres-catalog-counts", "void-helpers", "");
    let report = assert_saved_fixture_report(
        "postgres_catalog_counts_void_helpers",
        &[("helpers", root.clone(), root.join("config.yml"))],
        &[],
        &[],
    );
    let result = &report["helpers"]["report"];
    let findings = result["rules"].as_array().unwrap();
    for (shape, count) in [("materialized", 2), ("lateral", 3)] {
        let finding = findings.iter().find(|row| row["target"] == shape).unwrap();
        assert!(finding["message"]
            .as_str()
            .unwrap()
            .contains(&format!("from 0 to {count}")));
    }
    assert_eq!(result["advisories"].as_array().unwrap().len(), 2);
}
