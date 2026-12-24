use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_rules::key_column_types::{compile, evaluate, Options};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn rules_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/rules/postgres-key-column-types")
}

fn fixture_dir(scenario: &str) -> PathBuf {
    rules_root().join("fixture").join(scenario)
}

fn config_path(name: &str) -> PathBuf {
    rules_root().join("configs").join(name)
}

fn eval_with_config(schema_path: &Path, config_file: &Path) -> Vec<RuleFinding> {
    let yaml: serde_yaml::Value =
        serde_yaml::from_str(&std::fs::read_to_string(config_file).unwrap()).unwrap();
    let rule = &yaml["rules"][0];
    let message = rule
        .get("message")
        .and_then(serde_yaml::Value::as_str)
        .map(str::to_string);
    let mut raw_options = rule["options"].clone();
    if raw_options["schemaCatalogPath"].is_null() {
        raw_options["schemaCatalogPath"] = "schema.json".into();
    }
    let options: Options = serde_yaml::from_value(raw_options).unwrap();
    let compiled = compile(&options, message).unwrap();
    let catalog = SchemaCatalog::from_json(&std::fs::read_to_string(schema_path).unwrap()).unwrap();
    evaluate(&catalog, &compiled, &options.schema_catalog_path).unwrap()
}

fn targets(findings: &[RuleFinding]) -> BTreeSet<String> {
    findings
        .iter()
        .map(|finding| finding.target.clone().unwrap())
        .collect()
}

#[test]
fn refuses_to_guess_primary_key_constraint_identity_without_primary_index_metadata() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/key-column-types/catalogs/missing-primary-index.json");
    let source = std::fs::read_to_string(path).unwrap();
    let catalog = SchemaCatalog::from_json(&source).unwrap();
    let options: Options =
        serde_yaml::from_str("schemaCatalogPath: schema.json\nallowedTypes: [uuid]\n").unwrap();
    let compiled = compile(&options, None).unwrap();
    let error = evaluate(&catalog, &compiled, "schema.json").unwrap_err();
    assert!(
        error
            .to_string()
            .contains("has a primary key but no primary index name"),
        "{error:#}"
    );
    assert!(
        error.to_string().contains("regenerate the schema catalog"),
        "{error:#}"
    );
}

#[test]
fn refuses_empty_primary_and_foreign_key_column_lists() {
    for (fixture, expected) in [
        (
            "fail-empty-primary",
            "primary key orders.orders_pkey has no columns",
        ),
        (
            "fail-empty-foreign",
            "foreign key orders.invalid_fkey has no columns",
        ),
    ] {
        let source = std::fs::read_to_string(fixture_dir(fixture).join("schema.json")).unwrap();
        let catalog = SchemaCatalog::from_json(&source).unwrap();
        let options: Options =
            serde_yaml::from_str("schemaCatalogPath: schema.json\nallowedTypes: [uuid]\n").unwrap();
        let compiled = compile(&options, None).unwrap();
        let error = evaluate(&catalog, &compiled, "schema.json").unwrap_err();
        assert!(error.to_string().contains(expected), "{error:#}");
        assert!(
            error.to_string().contains("regenerate the schema catalog"),
            "{error:#}"
        );
    }
}

#[test]
fn evaluates_saved_key_column_type_scenarios_and_allowlists() {
    let pass = fixture_dir("pass");
    assert!(eval_with_config(&pass.join("schema.json"), &pass.join(".no-mistakes.yml")).is_empty());

    let suppressed = fixture_dir("pass-suppressed");
    assert!(eval_with_config(
        &suppressed.join("schema.json"),
        &suppressed.join(".no-mistakes.yml")
    )
    .is_empty());

    let fail = fixture_dir("fail");
    let fail_findings = eval_with_config(&fail.join("schema.json"), &fail.join(".no-mistakes.yml"));
    assert_eq!(
        targets(&fail_findings),
        BTreeSet::from([
            "constraint:composite_orders.composite_orders_pkey".into(),
            "constraint:legacy_order.legacy_order_fkey".into(),
            "constraint:partitioned_parent.partitioned_parent_pkey".into(),
            "constraint:partitioned_subparent.partitioned_subparent_pkey".into(),
        ])
    );

    let leaf = fixture_dir("fail-local-partition-fk");
    let leaf_findings = eval_with_config(&leaf.join("schema.json"), &leaf.join(".no-mistakes.yml"));
    assert_eq!(
        targets(&leaf_findings),
        BTreeSet::from(["constraint:partitioned_leaf.partitioned_leaf_external_fkey".into()])
    );

    let stale = fixture_dir("fail-stale-allow");
    let stale_findings =
        eval_with_config(&stale.join("schema.json"), &stale.join(".no-mistakes.yml"));
    assert_eq!(stale_findings.len(), 1, "{stale_findings:#?}");
    assert!(stale_findings[0]
        .message
        .contains("stale postgres-key-column-types allow entry"));
}

#[test]
fn preserves_display_types_enum_resolution_and_option_toggles() {
    let fail_display = fixture_dir("fail-display-types");
    assert_eq!(
        eval_with_config(
            &fail_display.join("schema.json"),
            &fail_display.join(".no-mistakes.yml")
        )
        .len(),
        3
    );
    assert_eq!(
        eval_with_config(
            &fail_display.join("schema.json"),
            &fail_display.join(".no-mistakes-numeric-allowed.yml")
        )
        .len(),
        2
    );

    let display = fixture_dir("display-types");
    let display_findings = eval_with_config(&display.join("schema.json"), &config_path("uuid.yml"));
    assert_eq!(display_findings.len(), 3);
    assert!(display_findings
        .iter()
        .any(|finding| finding.message.contains("numeric(10,2)")));
    assert!(display_findings
        .iter()
        .any(|finding| finding.message.contains("custom(foo)")));
    assert!(display_findings
        .iter()
        .any(|finding| finding.message.contains("custom(12 column")));

    let cross_schema = fixture_dir("cross-schema-enum").join("schema.json");
    assert!(eval_with_config(&cross_schema, &config_path("enum-on.yml")).is_empty());
    assert_eq!(
        eval_with_config(&cross_schema, &config_path("uuid.yml")).len(),
        1
    );

    let shadow = fixture_dir("external-enum-shadow").join("schema.json");
    assert_eq!(
        eval_with_config(&shadow, &config_path("enum-on.yml")).len(),
        1
    );

    let selected = fixture_dir("selected-schema-enum").join("schema.json");
    assert!(eval_with_config(&selected, &config_path("enum-on.yml")).is_empty());

    let mixed = fixture_dir("mixed").join("schema.json");
    assert!(!eval_with_config(&mixed, &config_path("broad.yml"))
        .iter()
        .any(|finding| finding
            .target
            .as_deref()
            .is_some_and(|target| target.contains("order_flags"))));
    let primary_off = eval_with_config(&mixed, &config_path("primary-off.yml"));
    assert!(primary_off
        .iter()
        .any(|finding| finding.message.contains("foreign key uses")));
    assert!(primary_off
        .iter()
        .all(|finding| !finding.message.contains("primary key uses")));
    let fk_off_uuid = eval_with_config(&mixed, &config_path("foreign-off-uuid.yml"));
    assert!(fk_off_uuid
        .iter()
        .any(|finding| finding.message.contains("primary key uses")));
    assert!(fk_off_uuid
        .iter()
        .all(|finding| !finding.message.contains("foreign key uses")));
    let fk_off_varchar = eval_with_config(&mixed, &config_path("foreign-off-varchar.yml"));
    assert!(fk_off_varchar
        .iter()
        .any(|finding| finding.message.contains("character varying column locale")));
    assert!(
        !eval_with_config(&mixed, &config_path("typmod-allowed.yml"))
            .iter()
            .any(|finding| finding.target.as_deref()
                == Some("constraint:locale_keys.locale_keys_pkey"))
    );
    let custom_msg = eval_with_config(&mixed, &config_path("review-message.yml"));
    assert!(!custom_msg.is_empty());
    assert!(custom_msg
        .iter()
        .all(|finding| finding.message.starts_with("review this key: ")));
}
