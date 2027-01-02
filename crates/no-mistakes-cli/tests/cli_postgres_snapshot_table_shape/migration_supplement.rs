#[test]
fn postgres_group_a_rules_locate_migration_findings() {
    let root = rules_path("postgres-table-shape", "fixture", "migration-shape");
    let report = assert_saved_fixture_report(
        "postgres_group_a_migrations",
        &[("all_rules", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &["--skip", "requires:schemaCatalogPath"],
    );
    let case = &report["all_rules"];
    assert_eq!(case["exitCode"], 1);
    assert_eq!(case["report"]["warnings"], serde_json::json!([]));
    let findings: Vec<_> = ["rules", "advisories"]
        .into_iter()
        .flat_map(|key| case["report"][key].as_array().unwrap())
        .collect();
    let rules: std::collections::BTreeSet<_> = findings
        .iter()
        .map(|finding| finding["rule"].as_str().unwrap())
        .collect();
    assert_eq!(rules.len(), 12, "{rules:?}");
    assert!(findings.iter().all(|finding| {
        finding["file"].as_str().unwrap().starts_with("migrations/")
            && finding["sourceLine"].is_string()
    }), "{findings:#?}");
    let array: Vec<_> = findings.iter().filter(|finding| finding["rule"] == "postgres-array-columns").collect();
    assert_eq!(array.len(), 1, "{array:#?}");
    assert_eq!(array[0]["sourceLine"], "ALTER TABLE \"order\" ADD COLUMN tags text[];");
}

#[test]
fn postgres_group_a_supplement_fills_unknown_shapes_only() {
    let root = rules_path("postgres-table-shape", "fixture", "migration-shape-supplement");
    let report = assert_saved_fixture_report(
        "postgres_group_a_supplement",
        &[
            ("supplemented", root.clone(), root.join(".no-mistakes.yml")),
            ("no_audit", root.clone(), root.join("no-audit.yml")),
            ("static", root.clone(), root.join("static.yml")),
        ],
        &[],
        &[],
    );
    let supplemented = report["supplemented"]["report"]["rules"].as_array().unwrap();
    let migration = report["static"]["report"]["rules"].as_array().unwrap();
    assert_eq!(migration.len(), 1, "{migration:#?}");
    assert_eq!(migration[0]["target"], "column:orders.active");
    assert_eq!(migration[0]["line"], 2);
    assert_eq!(supplemented.len(), 2, "{supplemented:#?}");
    assert_eq!(supplemented[0], migration[0]);
    assert_eq!(supplemented[1]["target"], "column:archived_orders.active");
    assert_eq!(supplemented[1]["line"], 6);
    assert_eq!(report["no_audit"], report["supplemented"]);
}

#[test]
fn postgres_table_shape_column_origin_snapshot() {
    let root = rules_path("postgres-table-shape", "fixture", "column-origin");
    assert_saved_fixture_report(
        "postgres_table_shape_column_origin",
        &[
            ("replay", root.clone(), root.join(".no-mistakes.yml")),
            ("unreadable", root.clone(), root.join("unreadable.yml")),
            ("missing", root.clone(), root.join("missing.yml")),
        ],
        &[],
        &["--skip", "requires:schemaCatalogPath"],
    );
}

#[test]
fn postgres_table_shape_partial_columns_snapshot() {
    let root = rules_path("postgres-table-shape", "fixture", "partial-columns");
    let report = assert_saved_fixture_report(
        "postgres_table_shape_partial_columns",
        &[
            ("source", root.clone(), root.join(".no-mistakes.yml")),
            ("candidates", root.clone(), root.join("candidates.yml")),
            ("strict", root.clone(), root.join("error.yml")),
            ("catalog", root.clone(), root.join("catalog.yml")),
        ],
        &[],
        &[],
    );
    let source = &report["source"]["report"];
    assert_eq!(source["advisories"].as_array().unwrap().len(), 12);
    assert_eq!(source["rules"].as_array().unwrap().len(), 2);
    let candidates = &report["candidates"]["report"];
    assert_eq!(candidates["advisories"].as_array().unwrap().len(), 4);
    assert_eq!(candidates["rules"].as_array().unwrap().len(), 3);
    let strict = &report["strict"]["report"];
    assert_eq!(strict["rules"].as_array().unwrap().len(), 2);
    assert_eq!(strict["advisories"], serde_json::json!([]));
    assert_eq!(report["catalog"]["report"]["advisories"], serde_json::json!([]));
}

#[test]
fn postgres_table_shape_partial_columns_standalone() {
    let root = rules_path("postgres-table-shape", "fixture", "partial-columns");
    let config = no_mistakes::config::v2::load_v2_config(&root, Some(&root.join("standalone.yml")))
        .unwrap();
    let files = no_mistakes::codebase::ts_source::discover_files(
        &root,
        &config.filesystem.skip_directories,
    );
    let findings = no_mistakes_register_postgres::postgres_table_shape::check_with_files(
        &root, &config, &files,
    )
    .unwrap();
    let prepared = no_mistakes_register_postgres::check_prepared_sql_rule(
        &root,
        &config,
        &files,
        &no_mistakes::codebase::rules::source_store_for_files(&files),
        "postgres-table-shape",
        |_, _, _, _, _| Ok(Vec::new()),
    )
    .unwrap();
    assert_eq!(findings, prepared);
    let mut gaps: Vec<_> = findings.iter().map(|f| f.target.as_deref().unwrap()).collect();
    gaps.sort_unstable();
    assert_eq!(
        gaps,
        [
            "ALTER TABLE INHERIT",
            "ALTER TABLE INHERIT",
            "CREATE TABLE INHERITS",
            "CREATE TABLE INHERITS",
            "CREATE TABLE INHERITS",
            "CREATE TABLE LIKE",
            "CREATE TABLE OF",
            "CREATE TABLE OF",
        ]
    );
}
