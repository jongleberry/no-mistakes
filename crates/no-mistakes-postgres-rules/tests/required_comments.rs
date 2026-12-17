use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_rules::required_comments::{
    compile_options, evaluate, Compiled, Evaluation, Options, RULE_ID,
};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
struct RuleDoc {
    rules: Vec<RuleEntry>,
}

#[derive(Deserialize)]
struct RuleEntry {
    options: serde_yaml::Value,
}

fn shared_catalog() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/postgres/required-comments")
}

fn fixture_dir(scenario: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-required-comments/fixture")
        .join(scenario)
}

fn config_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-required-comments/configs")
        .join(format!("{name}.yml"))
}

fn compile_from_file(path: &Path) -> Compiled {
    let raw = std::fs::read_to_string(path).unwrap();
    let mut doc: RuleDoc = serde_yaml::from_str(&raw).unwrap();
    let raw = &mut doc.rules[0].options;
    if raw["schemaCatalogPath"].is_null() {
        raw["schemaCatalogPath"] = "schema.json".into();
    }
    let options: Options = serde_yaml::from_value(raw.clone()).unwrap();
    compile_options(&options).unwrap()
}

fn run_with_config(root: &Path, config: &Path) -> Evaluation {
    let compiled = compile_from_file(config);
    let json = std::fs::read_to_string(root.join(&compiled.schema_catalog_path)).unwrap();
    let catalog = SchemaCatalog::from_json(&json).unwrap();
    evaluate(&compiled, &catalog)
}

#[test]
fn default_tables_min_length_and_all_objects_report_expected_targets_in_order() {
    let root = shared_catalog();
    let default = run_with_config(&root, &config_path("default-tables"));
    let targets: Vec<&str> = default
        .findings
        .iter()
        .map(|finding| {
            assert_eq!(finding.rule, RULE_ID);
            finding.target.as_deref().unwrap()
        })
        .collect();
    assert_eq!(
        targets,
        [
            "table:blank_rows",
            "table:events",
            "table:schema_migrations"
        ]
    );

    let min_10 = run_with_config(&root, &config_path("min-length-10"));
    assert!(min_10.findings.iter().any(|finding| {
        finding.target.as_deref() == Some("table:short_rows")
            && finding
                .message
                .contains("table comment is shorter than 10 characters.")
    }));
    assert!(min_10
        .findings
        .iter()
        .all(|finding| finding.target.as_deref() != Some("table:orders")));

    let all = run_with_config(&root, &config_path("all-objects"));
    let all_targets: Vec<&str> = all
        .findings
        .iter()
        .filter_map(|finding| finding.target.as_deref())
        .collect();
    for expected in [
        "table:events",
        "table:short_rows",
        "column:orders.secret",
        "column:orders.code",
        "column:orders.title",
        "view:open_orders",
        "view:blank_view",
        "view:tiny_view",
        "materialized-view:paid_orders",
    ] {
        assert!(
            all_targets.contains(&expected),
            "missing {expected}: {all_targets:?}"
        );
    }
    for absent in [
        "table:orders",
        "column:orders.note",
        "column:orders.id",
        "column:orders.vendor_id",
        "column:events.payload",
        "view:titled_orders",
    ] {
        assert!(
            !all_targets.contains(&absent),
            "unexpected {absent}: {all_targets:?}"
        );
    }
    assert_eq!(all.used_exempt_column_name_patterns, vec![true, true]);
}

#[test]
fn column_patterns_views_materialized_views_and_allowlists_behave_as_configured() {
    let root = shared_catalog();
    let col_patterns = run_with_config(&root, &config_path("column-patterns"));
    let col_targets: Vec<&str> = col_patterns
        .findings
        .iter()
        .filter_map(|finding| finding.target.as_deref())
        .collect();
    assert_eq!(
        col_targets,
        [
            "column:orders.code",
            "column:orders.secret",
            "column:orders.title"
        ]
    );

    let empty_patterns = run_with_config(&root, &config_path("empty-column-patterns"));
    assert!(empty_patterns
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("column:schema_migrations.version")));

    assert!(run_with_config(&root, &config_path("payload-columns"))
        .findings
        .is_empty());

    let views = run_with_config(&root, &config_path("views"));
    let view_targets: Vec<&str> = views
        .findings
        .iter()
        .filter_map(|finding| finding.target.as_deref())
        .collect();
    assert_eq!(view_targets, ["view:blank_view", "view:open_orders"]);

    let matviews = run_with_config(&root, &config_path("materialized-views"));
    let matview_targets: Vec<&str> = matviews
        .findings
        .iter()
        .filter_map(|finding| finding.target.as_deref())
        .collect();
    assert_eq!(matview_targets, ["materialized-view:paid_orders"]);

    let allow = run_with_config(&root, &config_path("allow"));
    assert!(allow.findings.iter().any(|finding| {
        finding
            .message
            .contains("stale postgres-required-comments allow entry: table:not_real")
    }));
    for allowed in [
        "table:schema_migrations",
        "column:orders.secret",
        "view:open_orders",
        "materialized-view:paid_orders",
    ] {
        assert!(allow
            .findings
            .iter()
            .all(|finding| finding.target.as_deref() != Some(allowed)));
    }

    let quoted = run_with_config(&root, &config_path("quoted-allow"));
    assert!(quoted.findings.iter().any(|finding| {
        finding
            .message
            .contains(r#"stale postgres-required-comments allow entry: table:"Events""#)
    }));
}

#[test]
fn quoted_dot_and_saved_pass_fail_stale_fixtures_match_expected_outcomes() {
    let dot_both = run_with_config(
        &fixture_dir("quoted-dot-both"),
        &config_path("quoted-dot-column"),
    );
    assert_eq!(dot_both.findings.len(), 1, "{:?}", dot_both.findings);
    assert_eq!(
        dot_both.findings[0].target.as_deref(),
        Some(r#"column:"""audit".log".id"#)
    );
    assert!(dot_both
        .findings
        .iter()
        .all(|finding| finding.target.as_deref() != Some(r#"column:"audit.log".id"#)));

    let dot_neighbor = run_with_config(
        &fixture_dir("quoted-dot-neighbor"),
        &config_path("quoted-dot-column"),
    );
    assert!(dot_neighbor.findings.iter().any(|finding| finding
        .message
        .contains("stale postgres-required-comments allow entry")));

    let dotted_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-column-check-constraints/fixture/dotted-allow");
    let quoted_table = run_with_config(&dotted_root, &config_path("quoted-table-only"));
    assert!(quoted_table.findings.is_empty());

    let pass_dir = fixture_dir("pass");
    assert!(
        run_with_config(&pass_dir, &pass_dir.join(".no-mistakes.yml"))
            .findings
            .is_empty()
    );

    let fail_dir = fixture_dir("fail");
    let fail = run_with_config(&fail_dir, &fail_dir.join(".no-mistakes.yml"));
    assert!(fail
        .findings
        .iter()
        .any(|finding| finding.message.contains("table has no COMMENT ON TABLE")));

    let stale_dir = fixture_dir("fail-stale-allow");
    let stale = run_with_config(&stale_dir, &stale_dir.join(".no-mistakes.yml"));
    assert!(stale.findings.iter().any(|finding| {
        finding
            .message
            .contains("stale postgres-required-comments allow entry: table:missing")
    }));
}
