use super::*;
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Deserialize)]
struct RuleDoc {
    rules: Vec<RuleEntry>,
}

#[derive(Deserialize)]
struct RuleEntry {
    message: Option<String>,
    #[serde(default)]
    options: Option<serde_yaml::Value>,
}

fn config_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-polymorphic-target/configs")
        .join(format!("{name}.yml"))
}

fn load_rule(name: &str) -> RuleEntry {
    let raw = std::fs::read_to_string(config_path(name)).unwrap();
    let doc: RuleDoc = serde_yaml::from_str(&raw).unwrap();
    doc.rules.into_iter().next().unwrap()
}

#[test]
fn typed_options_round_trip_the_saved_public_contract() {
    let rule = load_rule("allow");
    let options: Options = serde_yaml::from_value(
        rule.options
            .unwrap_or(serde_yaml::Value::Mapping(Default::default())),
    )
    .unwrap();
    let json = serde_json::to_value(&options).unwrap();
    assert_eq!(json["schemaCatalogPath"], "schema.json");
    assert_eq!(json["typeSuffix"], "_type");
    assert_eq!(json["idSuffix"], "_id");
    assert_eq!(json["allow"][0]["column"], "audit_entries.subject_id");
    assert_eq!(
        json["allow"][0]["reason"],
        "immutable audit history preserves deleted subjects"
    );
    let restored: Options =
        serde_yaml::from_str(&serde_yaml::to_string(&options).unwrap()).unwrap();
    assert_eq!(serde_json::to_value(restored).unwrap(), json);
}

#[test]
fn compile_rejects_invalid_options_before_reading_a_catalog() {
    for (name, expected) in [
        ("missing-path", "schemaCatalogPath: required"),
        ("empty-type-suffix", "typeSuffix: must not be empty"),
        ("empty-id-suffix", "idSuffix: must not be empty"),
        ("same-suffix", "typeSuffix and idSuffix must be different"),
        ("bad-reason", "needs a reason"),
        ("invalid-allow", "table.column"),
        ("duplicate-allow", "duplicate entry"),
        ("unknown-option", "unknown field"),
    ] {
        let rule = load_rule(name);
        let raw_options = rule
            .options
            .unwrap_or_else(|| serde_yaml::Value::Mapping(Default::default()));
        let result = serde_yaml::from_value::<Options>(raw_options)
            .map_err(anyhow::Error::from)
            .and_then(|options| compile(&options, rule.message));
        let error = result.err().unwrap();
        assert!(error.to_string().contains(expected), "{name}: {error}");
    }
}
