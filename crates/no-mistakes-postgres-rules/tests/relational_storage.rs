use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_rules::relational_storage::{compile, evaluate, Compiled, Options};
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Deserialize)]
struct RuleDoc {
    rules: Vec<RuleEntry>,
}

#[derive(Deserialize)]
struct RuleEntry {
    message: Option<String>,
    options: serde_yaml::Value,
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-relational-storage/fixture")
        .join(name)
}

fn config_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-relational-storage/configs")
        .join(format!("{name}.yml"))
}

fn compile_config(name: &str) -> anyhow::Result<Compiled> {
    let raw = std::fs::read_to_string(config_path(name))?;
    let doc: RuleDoc = serde_yaml::from_str(&raw)?;
    let rule = &doc.rules[0];
    let mut raw_options = rule.options.clone();
    if name != "missing-path" && raw_options["schemaCatalogPath"].is_null() {
        raw_options["schemaCatalogPath"] = "schema.json".into();
    }
    let options: Options = serde_yaml::from_value(raw_options)?;
    compile(&options, rule.message.clone())
}

fn evaluation(
    name: &str,
    config: &str,
) -> no_mistakes_postgres_rules::relational_storage::Evaluation {
    let compiled = compile_config(config).unwrap();
    let json = std::fs::read_to_string(fixture(name).join("schema.json")).unwrap();
    let catalog = SchemaCatalog::from_json(&json).unwrap();
    evaluate(&compiled, &catalog, "schema.json")
}

fn messages(name: &str, config: &str) -> Vec<String> {
    evaluation(name, config)
        .findings
        .into_iter()
        .map(|finding| finding.message)
        .collect()
}

#[test]
fn fail_catalog_reports_each_policy_and_keeps_keys_quiet() {
    let messages = messages("fail", "catalog");
    assert_eq!(messages.len(), 7, "{messages:#?}");
    for expected in [
        "column:orders.owner_id: column is a uuid identifier with no foreign key",
        "column:orders.coupon_ids: column is a uuid[] array",
        "column:orders.matrix_ids: column is a uuid[] array",
        "column:orders.note: column is jsonb and is not listed in opaqueJson",
        "column:orders.meta: column is json and is not listed in opaqueJson",
        "column:orders.kind: column type widget_kind is not a built-in",
        "column:orders.login: column type user_id is not a built-in",
    ] {
        assert!(
            messages.iter().any(|message| message.contains(expected)),
            "{expected}: {messages:#?}"
        );
    }
    for quiet in [
        "customer_id",
        "legacy_owner_id",
        "tenant_id",
        "member_id",
        "catalog_uuid",
        "title",
        "serial_key",
        "flag",
        "span",
        ".tags",
        ".id:",
    ] {
        assert!(
            messages.iter().all(|message| !message.contains(quiet)),
            "{quiet}: {messages:#?}"
        );
    }
}

#[test]
fn reviewed_catalog_is_silent_and_encoded_ids_change_only_login() {
    assert!(messages("pass", "pass").is_empty());
    let encoded = messages("fail", "encoded");
    assert_eq!(encoded.len(), 7, "{encoded:#?}");
    assert!(encoded
        .iter()
        .any(|message| message.contains("column:orders.login: column is a user_id identifier")));
    assert!(encoded
        .iter()
        .all(|message| !message.contains("column type user_id")));
    let custom = messages("fail", "custom-message");
    assert_eq!(custom.len(), 7, "{custom:#?}");
    assert!(custom
        .iter()
        .all(|message| message.contains("store the reference in a child table")));
}

#[test]
fn enums_keep_quoted_names_distinct_from_other_schemas() {
    let messages = messages("enums", "catalog");
    assert_eq!(messages.len(), 2, "{messages:#?}");
    let text = messages.join("\n");
    assert!(text.contains("column:orders.bare") && text.contains("column:orders.stripped"));
    assert!(!text.contains("column:orders.quoted") && !text.contains("column:orders.local"));
    assert!(!text.contains("column:orders.qualified") && !text.contains("column:orders.dotted"));
}

#[test]
fn stale_exceptions_keep_policy_text_without_a_legacy_stale_reporter() {
    let evaluation = evaluation("stale", "stale");
    let messages: Vec<_> = evaluation
        .findings
        .iter()
        .map(|finding| finding.message.as_str())
        .collect();
    for expected in [
        "column:orders.note: reviewed relational storage",
        "column:orders.coupon_ids: reviewed relational storage",
    ] {
        assert!(
            messages.iter().any(|message| message.contains(expected)),
            "{expected}: {messages:#?}"
        );
    }
    assert_eq!(messages.len(), 2, "{messages:#?}");
    assert_eq!(evaluation.used_opaque_ids, [false, false, false, false]);
    assert_eq!(evaluation.used_opaque_json, [false]);
    assert_eq!(evaluation.used_aliases, [false]);
}

#[test]
fn overlapping_opaque_ids_credit_only_proven_alias_usage() {
    let mismatch = messages("mismatch", "mismatch");
    assert!(mismatch
        .iter()
        .any(|message| message.contains("column:orders.owner_id: use a foreign key")));
    assert!(mismatch.iter().any(|message| message.contains(
        "alias entry column:orders.owner_id is not a generated foreign-key or self-root alias"
    ) && !message.contains("use a foreign key")));
    assert!(mismatch.iter().all(|message| !message.contains("stale")));
    let opaque = evaluation("opaque-alias", "opaque-alias");
    assert!(opaque.findings.is_empty(), "{:#?}", opaque.findings);
    assert_eq!(opaque.used_opaque_ids, [true]);
    assert_eq!(opaque.used_aliases, [false]);
}

#[test]
fn bad_configs_fail_during_option_parsing_or_compilation() {
    for (name, expected) in [
        ("missing-path", "schemaCatalogPath: required"),
        ("bad-reason", "needs a reason"),
        ("invalid-object", "expected column:<table>.<column>"),
        ("duplicate", "duplicate entry"),
        ("unknown-option", "unknown field"),
        ("empty-type", "expected a scalar type"),
    ] {
        let error = compile_config(name).unwrap_err().to_string();
        assert!(error.contains(expected), "{name}: {error}");
    }
}
