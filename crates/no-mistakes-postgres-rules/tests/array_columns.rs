use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_rules::array_columns::{compile, evaluate, Options, RULE_ID};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

fn fixture_dir(scenario: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-array-columns/fixture")
        .join(scenario)
}

fn config_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-array-columns/configs")
        .join(name)
}

fn load_options(path: &Path) -> (Options, Option<String>) {
    let yaml: serde_yaml::Value =
        serde_yaml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let rule = &yaml["rules"][0];
    let mut options = rule["options"].clone();
    if !yaml["postgresCatalog"].is_null() {
        options["schemaCatalogPath"] = "schema.json".into();
    }
    let options: Options = serde_yaml::from_value(options).unwrap();
    let message = rule["message"].as_str().map(str::to_string);
    (options, message)
}

fn eval_with_config(scenario: &str, cfg: &Path) -> Vec<RuleFinding> {
    let (options, message) = load_options(cfg);
    let compiled = compile(&options, message).unwrap();
    let schema_path = fixture_dir(scenario).join(&options.schema_catalog_path);
    let catalog = SchemaCatalog::from_json(&std::fs::read_to_string(schema_path).unwrap()).unwrap();
    evaluate(&catalog, &compiled, &options.schema_catalog_path)
}

#[test]
fn passes_allowed_non_array_and_element_type_exemptions() {
    for (scenario, cfg) in [
        ("pass", fixture_dir("pass").join(".no-mistakes.yml")),
        ("orders-note", config_path("catalog.yml")),
        ("oauth-redirect-uris", config_path("allow-oauth.yml")),
        (
            "orders-tag-names",
            config_path("issue-3030-valid-column.yml"),
        ),
        ("report-types", config_path("allow-enum.yml")),
        ("weekday-enum", config_path("allow-enum.yml")),
        ("sensor-samples", config_path("allow-smallint.yml")),
        ("metric-buckets", config_path("allow-integer.yml")),
        ("label-names", config_path("allow-character-varying.yml")),
        ("coupon-ids", config_path("empty-never.yml")),
    ] {
        let findings = eval_with_config(scenario, &cfg);
        assert!(findings.is_empty(), "{scenario}: {findings:#?}");
    }
}

#[test]
fn flags_array_columns_multidimensional_spaced_and_custom_message_cases() {
    for (scenario, cfg, target, snippet) in [
        (
            "fail",
            fixture_dir("fail").join(".no-mistakes.yml"),
            "column:orders.tag_names",
            "column is an array (text[])",
        ),
        (
            "fail",
            config_path("custom-message.yml"),
            "column:orders.tag_names",
            "store the values in a child table: schema.json: column:orders.tag_names: ",
        ),
        (
            "orders-tag-names",
            config_path("catalog.yml"),
            "column:orders.tag_names",
            "column is an array (text[])",
        ),
        (
            "label-names",
            config_path("catalog.yml"),
            "column:labels.names",
            "column is an array (character varying[])",
        ),
        (
            "metric-buckets",
            config_path("catalog.yml"),
            "column:metrics.buckets",
            "column is an array (integer[][])",
        ),
        (
            "weekday-enum",
            config_path("catalog.yml"),
            "column:shipments.weekdays",
            "column is an array (weekday[])",
        ),
        (
            "audit-report-types",
            config_path("allow-enum.yml"),
            "column:reports.kinds",
            "column is an array (audit.report_types[])",
        ),
        (
            "external-enum-domain-shadow",
            config_path("allow-enum.yml"),
            "column:domain_arrays.values",
            "column is an array (priority[])",
        ),
    ] {
        let findings = eval_with_config(scenario, &cfg);
        assert_eq!(findings.len(), 1, "{scenario}: {findings:#?}");
        assert_eq!(findings[0].rule, RULE_ID);
        assert_eq!(findings[0].target.as_deref(), Some(target));
        assert!(findings[0].message.contains(snippet), "{findings:#?}");
    }
}

#[test]
fn never_allow_element_types_reject_uuids_and_cannot_be_excused() {
    for (scenario, expected_snippet) in [
        ("coupon-ids", "column is a uuid[] array"),
        ("coupon-ids-mixed-case", "column is a Uuid[] array"),
        ("coupon-ids-nested", "column is a uuid[] array"),
    ] {
        let findings = eval_with_config(scenario, &config_path("catalog.yml"));
        assert_eq!(findings.len(), 1, "{scenario}: {findings:#?}");
        assert_eq!(
            findings[0].target.as_deref(),
            Some("column:orders.coupon_ids")
        );
        assert!(
            findings[0].message.contains(expected_snippet),
            "{findings:#?}"
        );
    }

    let findings = eval_with_config("orders-tags-and-coupons", &config_path("allow-coupon.yml"));
    let messages: Vec<&str> = findings
        .iter()
        .map(|finding| finding.message.as_str())
        .collect();
    assert_eq!(
        messages,
        [
            "schema.json: column:orders.coupon_ids: allow entry column:\"orders\".coupon_ids cannot excuse a uuid[] column",
            "schema.json: column:orders.coupon_ids: column is a uuid[] array; model each reference as a child row with a foreign key (uuid arrays cannot be allowlisted)",
            "schema.json: column:orders.tag_names: column is an array (text[]); store the values as child rows or an enum, or add an allow entry with a reason",
        ]
    );
}

#[test]
fn stale_allow_and_invalid_object_kind_are_reported() {
    for (scenario, cfg) in [
        (
            "fail-stale-allow",
            fixture_dir("fail-stale-allow").join(".no-mistakes.yml"),
        ),
        ("accounts-display-name", config_path("stale-allow.yml")),
    ] {
        let findings = eval_with_config(scenario, &cfg);
        assert_eq!(findings.len(), 1, "{scenario}: {findings:#?}");
        assert_eq!(
            findings[0].target.as_deref(),
            Some("column:accounts.missing")
        );
        assert!(
            findings[0]
                .message
                .contains("stale postgres-array-columns allow entry: column:accounts.missing"),
            "{findings:#?}"
        );
    }

    let (options, message) = load_options(&config_path("issue-3030-invalid-kind.yml"));
    let error = compile(&options, message)
        .err()
        .expect("invalid object ref");
    assert!(
        error
            .to_string()
            .contains("invalid object ref table:records (expected column:<table>.<column>)"),
        "{error}"
    );
}
