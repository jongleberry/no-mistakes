use no_mistakes_postgres_engine::catalog::supplement::migration_shape_projection;
use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_rules::table_shape::{compile, evaluate, Options};
use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn selector_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-table-shape/fixture/selectors")
        .join(name)
}

fn load_options(config_path: &Path) -> Options {
    let yaml: serde_yaml::Value =
        serde_yaml::from_str(&std::fs::read_to_string(config_path).unwrap()).unwrap();
    let mut options = yaml["rules"][0]["options"].clone();
    if options["schemaCatalogPath"].is_null() {
        options["schemaCatalogPath"] = "schema.json".into();
    }
    serde_yaml::from_value(options).unwrap()
}

fn eval_sql_fixture(dir: &Path, sql_rel: &str, config_name: &str) -> Vec<String> {
    let sql_path = dir.join(sql_rel);
    let facts = extract_migration_facts(&std::fs::read_to_string(&sql_path).unwrap());
    let state = SchemaState::from_named_files(&[(sql_rel, &facts)]);
    let catalog = migration_shape_projection(&state, Some("public"), None).unwrap();
    let options = load_options(&dir.join(config_name));
    let compiled = compile(&options, None).unwrap();
    evaluate(compiled, &catalog, None)
        .unwrap()
        .into_iter()
        .map(|finding| finding.message)
        .collect()
}

fn eval_json_fixture(dir: &Path, config_name: &str) -> Vec<String> {
    let catalog =
        SchemaCatalog::from_json(&std::fs::read_to_string(dir.join("schema.json")).unwrap())
            .unwrap();
    let options = load_options(&dir.join(config_name));
    let compiled = compile(&options, None).unwrap();
    evaluate(compiled, &catalog, None)
        .unwrap()
        .into_iter()
        .map(|finding| finding.message)
        .collect()
}

#[test]
fn uuidv7_and_generated_from_fixtures_match_expected_tables() {
    let dir = selector_dir("uuidv7-created-at");
    let findings = eval_sql_fixture(&dir, "migrations/01_init.sql", ".no-mistakes.yml");
    assert_eq!(findings.len(), 7, "{findings:#?}");
    assert!(findings.iter().any(|m| m.contains("table:bad_default_now")));
    assert!(findings
        .iter()
        .any(|m| m.contains("table:bad_other_column")));
    assert!(findings
        .iter()
        .any(|m| m.contains("table:bad_compound_expr")));
    assert!(findings
        .iter()
        .any(|m| m.contains("table:bad_at_time_zone")));
    assert!(findings
        .iter()
        .any(|m| m.contains("table:bad_other_function")));
    assert!(findings
        .iter()
        .any(|m| m.contains("table:bad_alter_default")));
    assert!(findings
        .iter()
        .any(|m| m.contains("table:bad_composite_pk")));

    let qualified = eval_sql_fixture(&dir, "migrations/01_init.sql", "qualified-fn.yml");
    assert_eq!(qualified.len(), 1, "{qualified:#?}");
    assert!(qualified[0].contains("table:qualified_pg_catalog"));
}

#[test]
fn minor_units_captures_and_alternatives_cover_numbered_named_and_typed() {
    let dir = selector_dir("minor-units");
    let findings = eval_sql_fixture(&dir, "migrations/01_init.sql", ".no-mistakes.yml");
    assert_eq!(findings.len(), 2, "{findings:#?}");
    assert!(findings.iter().any(|m| m.contains("price_currency_code")));
    assert!(findings
        .iter()
        .any(|m| m.contains("shipping_currency_code")));

    let named = eval_sql_fixture(&dir, "migrations/01_init.sql", "named-capture.yml");
    assert_eq!(named.len(), 1, "{named:#?}");
    assert!(named[0].contains("missing required column price_currency_code"));

    let typed = eval_sql_fixture(&dir, "migrations/01_init.sql", "typed-names.yml");
    assert_eq!(typed.len(), 1, "{typed:#?}");
    assert!(typed[0].contains("with type text, NOT NULL"));
}

#[test]
fn stored_columns_only_and_unanalyzable_and_incomplete_fixtures_work() {
    let stored = selector_dir("stored-only");
    let filtered = eval_sql_fixture(&stored, "migrations/01_init.sql", ".no-mistakes.yml");
    assert_eq!(filtered.len(), 2, "{filtered:#?}");
    assert!(filtered.iter().any(|m| m.contains("table:bad_stored_pair")));
    assert!(filtered
        .iter()
        .any(|m| m.contains("table:bad_direct_forbidden")));

    let all = eval_sql_fixture(&stored, "migrations/01_init.sql", "default-off.yml");
    assert_eq!(all.len(), 2, "{all:#?}");
    assert!(all
        .iter()
        .any(|m| m.contains("table:ok_generated_stored_id")));

    let unanalyzable = selector_dir("unanalyzable-expr");
    let expr_findings = eval_json_fixture(&unanalyzable, ".no-mistakes.yml");
    let unanalyzable_count = expr_findings
        .iter()
        .filter(|m| m.contains("unanalyzable"))
        .count();
    assert_eq!(unanalyzable_count, 7, "{expr_findings:#?}");
    assert!(expr_findings
        .iter()
        .any(|m| m.contains("with generated as uuid_extract_timestamp(id)")));

    let scope = selector_dir("scope-narrowing");
    let incomplete = eval_sql_fixture(&scope, "migrations/01_incomplete.sql", "incomplete.yml");
    assert!(incomplete.is_empty(), "{incomplete:#?}");

    let dollar = selector_dir("literal-dollar");
    let dollar_findings = eval_sql_fixture(&dollar, "migrations/01_init.sql", ".no-mistakes.yml");
    assert_eq!(dollar_findings.len(), 3, "{dollar_findings:#?}");
    assert!(dollar_findings
        .iter()
        .any(|m| m.contains("table:bad_price_usd")
            && m.contains("missing required column price$usd")));
    assert!(dollar_findings
        .iter()
        .any(|m| m.contains("table:bad_price_double_dollar")
            && m.contains("missing required column price$$code")));
    assert!(dollar_findings
        .iter()
        .any(|m| m.contains("table:bad_escaped_dollar")
            && m.contains("missing required column price$code")));
}

#[test]
fn pattern_and_duplicate_expanded_targets_preserve_existing_behavior() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/postgres/table-shape");
    let catalog =
        SchemaCatalog::from_json(&std::fs::read_to_string(dir.join("schema.json")).unwrap())
            .unwrap();
    let config_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-table-shape/configs/main.yml");
    let options = load_options(&config_path);
    let compiled = compile(&options, None).unwrap();
    let targets: BTreeSet<_> = evaluate(compiled, &catalog, None)
        .unwrap()
        .into_iter()
        .filter_map(|finding| finding.target)
        .collect();
    assert!(targets.contains("table:bad_revisions"));
    assert!(targets.contains("table:order_history"));
}
