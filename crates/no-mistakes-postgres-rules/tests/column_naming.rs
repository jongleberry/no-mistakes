use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_rules::column_naming::{compile, evaluate, Evaluation, Options, RULE_ID};
use serde::Deserialize;
use std::path::Path;

#[derive(Deserialize)]
struct FixtureConfig {
    rules: Vec<FixtureRule>,
}

#[derive(Deserialize)]
struct FixtureRule {
    options: Options,
}

fn evaluate_fixture(scenario: &str) -> Evaluation {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-column-naming/fixture")
        .join(scenario);
    let config_raw = std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap();
    let mut config: FixtureConfig = serde_yaml::from_str(&config_raw).unwrap();
    let options = &mut config.rules[0].options;
    if options.schema_catalog_path.is_empty() {
        options.schema_catalog_path = "schema.json".into();
    }
    let catalog_raw = std::fs::read_to_string(root.join(&options.schema_catalog_path)).unwrap();
    let catalog = SchemaCatalog::from_json(&catalog_raw).unwrap();
    let compiled = compile(options, None).unwrap();
    evaluate(&catalog, &compiled, &options.schema_catalog_path)
}

#[test]
fn evaluates_saved_pass_fail_and_stale_allow_fixtures() {
    let pass = evaluate_fixture("pass");
    assert!(pass.findings.is_empty(), "{:#?}", pass.findings);

    let fail = evaluate_fixture("fail");
    assert_eq!(fail.findings.len(), 1, "{:#?}", fail.findings);
    assert_eq!(fail.findings[0].rule, RULE_ID);
    assert_eq!(
        fail.findings[0].target.as_deref(),
        Some("column:accounts.active")
    );

    let stale = evaluate_fixture("fail-stale-allow");
    assert_eq!(stale.findings.len(), 1, "{:#?}", stale.findings);
    assert!(
        stale.findings[0]
            .message
            .contains("stale postgres-column-naming allow entry"),
        "{:#?}",
        stale.findings
    );
}

#[test]
fn empty_catalog_keeps_ignore_pattern_unused() {
    let options: Options = serde_yaml::from_str(
        "schemaCatalogPath: schema.json\nignoreTablePatterns: ['^ignored_']\n",
    )
    .unwrap();
    let compiled = compile(&options, None).unwrap();
    let catalog = SchemaCatalog::default();
    let evaluation = evaluate(&catalog, &compiled, "schema.json");
    assert!(evaluation.findings.is_empty(), "{:#?}", evaluation.findings);
    assert_eq!(evaluation.used_ignore_patterns, vec![false]);
}

#[test]
fn forbidden_types_evaluates_saved_migration_fixture() {
    use no_mistakes_postgres_engine::catalog::supplement::migration_shape_projection;
    use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};

    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-column-naming/fixture/forbidden-types");
    let sql = std::fs::read_to_string(root.join("migrations/01_money.sql")).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_named_files(&[("migrations/01_money.sql", &facts)]);
    let catalog = migration_shape_projection(&state, Some("public"), None).unwrap();

    let run = |config_name: &str| {
        let raw = std::fs::read_to_string(root.join(config_name)).unwrap();
        let mut config: FixtureConfig = serde_yaml::from_str(&raw).unwrap();
        let options = &mut config.rules[0].options;
        options.schema_catalog_path = "migrations/01_money.sql".into();
        let compiled = compile(options, None).unwrap();
        evaluate(&catalog, &compiled, &options.schema_catalog_path)
    };

    let all = run(".no-mistakes.yml");
    assert_eq!(all.findings.len(), 8, "{:#?}", all.findings);
    assert!(all
        .findings
        .iter()
        .all(|f| f.message.contains("is forbidden")));

    let skipped = run("skip-generated.yml");
    assert_eq!(skipped.findings.len(), 7, "{:#?}", skipped.findings);
    assert!(skipped
        .findings
        .iter()
        .all(|f| f.target.as_deref() != Some("column:orders.computed_price")));
}

#[test]
fn canonical_pg_type_aliases_match_forbidden_allowed_and_type_rules() {
    use no_mistakes_postgres_engine::catalog::supplement::migration_shape_projection;
    use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};

    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-column-naming/fixture/type-aliases");
    let sql = std::fs::read_to_string(root.join("migrations/01_aliases.sql")).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_named_files(&[("migrations/01_aliases.sql", &facts)]);
    let catalog = migration_shape_projection(&state, Some("public"), None).unwrap();

    let raw = std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap();
    let mut config: FixtureConfig = serde_yaml::from_str(&raw).unwrap();
    let options = &mut config.rules[0].options;
    options.schema_catalog_path = "migrations/01_aliases.sql".into();
    let compiled = compile(options, None).unwrap();
    let result = evaluate(&catalog, &compiled, &options.schema_catalog_path);

    let targets: std::collections::BTreeSet<_> = result
        .findings
        .iter()
        .filter_map(|f| f.target.as_deref())
        .collect();
    assert_eq!(result.findings.len(), 22, "{:#?}", result.findings);
    assert!(targets.contains("column:alias_checks.bad_decimal"));
    assert!(targets.contains("column:alias_checks.bad_decimal_arr"));
    assert!(targets.contains("column:alias_checks.bad_dec"));
    assert!(targets.contains("column:alias_checks.bad_dec_arr"));
    assert!(targets.contains("column:alias_checks.bad_float4"));
    assert!(targets.contains("column:alias_checks.bad_float4_arr"));
    assert!(targets.contains("column:alias_checks.bad_float8"));
    assert!(targets.contains("column:alias_checks.bad_float8_arr"));
    assert!(targets.contains("column:alias_checks.bad_float"));
    assert!(targets.contains("column:alias_checks.bad_float_24"));
    assert!(targets.contains("column:alias_checks.bad_float_53"));
    assert!(targets.contains("column:alias_checks.bad_float_arr"));
    assert!(targets.contains("column:alias_checks.bad_int4"));
    assert!(targets.contains("column:alias_checks.bad_int4_arr"));
    assert!(targets.contains("column:alias_checks.bad_bool"));
    assert!(targets.contains("column:alias_checks.bad_bool_arr"));
    assert!(targets.contains("column:alias_checks.bad_varchar"));
    assert!(targets.contains("column:alias_checks.bad_varchar_arr"));
    assert!(targets.contains("column:alias_checks.bad_timestamptz_at"));
    assert!(targets.contains("column:alias_checks.bad_timestamptz_arr"));
    assert!(targets.contains("column:alias_checks.bad_count"));
    assert!(targets.contains("column:alias_checks.updated_on"));
}

#[test]
fn decimal_alias_reports_type_rule_and_accepts_name_type_rule_twin() {
    use no_mistakes_postgres_engine::catalog::supplement::migration_shape_projection;
    use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};

    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-column-naming/fixture/alias-behavior-change");
    let sql = std::fs::read_to_string(root.join("migrations/01_decimal_alias.sql")).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_named_files(&[("migrations/01_decimal_alias.sql", &facts)]);
    let catalog = migration_shape_projection(&state, Some("public"), None).unwrap();

    let raw = std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap();
    let mut config: FixtureConfig = serde_yaml::from_str(&raw).unwrap();
    let options = &mut config.rules[0].options;
    options.schema_catalog_path = "migrations/01_decimal_alias.sql".into();
    let compiled = compile(options, None).unwrap();
    let result = evaluate(&catalog, &compiled, &options.schema_catalog_path);

    assert_eq!(result.findings.len(), 1, "{:#?}", result.findings);
    assert_eq!(
        result.findings[0].target.as_deref(),
        Some("column:invoices.price")
    );
    assert!(result.findings[0]
        .message
        .contains("numeric column name does not match _amount$"));
}
