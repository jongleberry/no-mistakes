use super::{
    compile, proof::proven_columns, Options, PostgresColumnCheckAllowEntry,
    PostgresColumnCheckPredicate, PostgresColumnCheckRequirement, RULE_ID,
};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-column-check-constraints")
}

fn proven(definition: &str) -> Vec<String> {
    proven_columns(definition).into_iter().collect()
}

#[test]
fn typed_options_round_trip_the_saved_public_contract() {
    let raw = std::fs::read_to_string(fixture_dir().join("configs/allow.yml")).unwrap();
    let doc: serde_yaml::Value = serde_yaml::from_str(&raw).unwrap();
    let options: Options = serde_yaml::from_value(doc["rules"][0]["options"].clone()).unwrap();
    let json = serde_json::to_value(&options).unwrap();
    assert_eq!(json["schemaCatalogPath"], "schema.json");
    assert_eq!(json["columns"][0]["require"], "non-negative");
    assert_eq!(json["allow"][0]["column"], "metrics.missing_count");
    assert_eq!(json["allow"][0]["reason"], "signed delta by design");
    let restored: Options =
        serde_yaml::from_str(&serde_yaml::to_string(&options).unwrap()).unwrap();
    assert_eq!(serde_json::to_value(restored).unwrap(), json);
}

#[test]
fn compile_accepts_integer_aliases_and_rejects_invalid_options() {
    let valid = Options {
        schema_catalog_path: "schema.json".to_string(),
        columns: vec![PostgresColumnCheckRequirement {
            pattern: "*_count".to_string(),
            types: vec![
                "smallint".into(),
                "int2".into(),
                "integer".into(),
                "int".into(),
                "int4".into(),
                "bigint".into(),
                "int8".into(),
            ],
            require: PostgresColumnCheckPredicate::NonNegative,
        }],
        allow: vec![PostgresColumnCheckAllowEntry {
            column: "metrics.missing_count".to_string(),
            reason: "signed delta".to_string(),
        }],
    };
    let compiled = compile(&valid, Some("custom message".to_string())).unwrap();
    assert_eq!(compiled.requirements.len(), 1);
    assert_eq!(
        compiled.requirements[0].types,
        ["smallint", "smallint", "integer", "integer", "integer", "bigint", "bigint"]
    );
    assert_eq!(compiled.message.as_deref(), Some("custom message"));

    let mut bad_pattern = valid.clone();
    bad_pattern.columns[0].pattern = "  ".to_string();
    assert!(compile(&bad_pattern, None)
        .err()
        .unwrap()
        .to_string()
        .contains("pattern and types must be nonempty"));

    let mut empty_types = valid.clone();
    empty_types.columns[0].types.clear();
    assert!(compile(&empty_types, None)
        .err()
        .unwrap()
        .to_string()
        .contains("pattern and types must be nonempty"));

    let mut bad_type = valid.clone();
    bad_type.columns[0].types = vec!["numeric".to_string()];
    assert!(compile(&bad_type, None)
        .err()
        .unwrap()
        .to_string()
        .contains("unsupported integer type numeric"));

    let mut bad_glob = valid.clone();
    bad_glob.columns[0].pattern = "[".to_string();
    assert!(compile(&bad_glob, None)
        .err()
        .unwrap()
        .to_string()
        .contains(RULE_ID));

    let mut bad_allow = valid.clone();
    bad_allow.allow[0].column = "missing_dot".to_string();
    assert!(compile(&bad_allow, None)
        .err()
        .unwrap()
        .to_string()
        .contains("expected table.column, got missing_dot"));
}

#[test]
fn proof_handles_bounds_casts_conjunctions_disjunctions_and_rejects_unsafe_checks() {
    assert_eq!(proven("CHECK (a >= 0)"), ["a"]);
    assert_eq!(proven("CHECK (0 <= a)"), ["a"]);
    assert_eq!(proven("CHECK (a > -1)"), ["a"]);
    assert_eq!(proven("CHECK (-1 < a)"), ["a"]);
    assert_eq!(proven("CHECK (a = 0)"), ["a"]);
    assert_eq!(proven("CHECK (0 = a)"), ["a"]);
    assert_eq!(proven("CHECK (a IS NULL)"), ["a"]);
    assert_eq!(
        proven("CHECK (((\"CaseCol\")) >= '0'::integer)"),
        ["CaseCol"]
    );
    assert_eq!(proven("CHECK (a > (-1)::int4)"), ["a"]);
    assert_eq!(proven("CHECK (a >= (0)::bigint)"), ["a"]);
    assert_eq!(proven("CHECK (a >= 0 AND b > -1)"), ["a", "b"]);
    assert_eq!(proven("CHECK ((a IS NULL OR a >= 0))"), ["a"]);
    assert_eq!(proven("CHECK ((a >= 0 AND b >= 0) OR (a = 0))"), ["a"]);

    let empty = BTreeSet::<String>::new();
    for unsafe_or_invalid in [
        "CHECK ('unterminated",
        "UNIQUE (a)",
        "CHECK (a >= 0) EXTRA",
        "CHECK (a >= 0) NOT ENFORCED",
        "CHECK (NOT (a < 0))",
        "CHECK (a != -1)",
        "CHECK (a >= -1)",
        "CHECK (a > -2)",
        "CHECK (a = -1)",
        "CHECK (a >= 0 OR b >= 0)",
        "CHECK (coalesce(a, 0) >= 0)",
        "CHECK (a >= '0')",
        "CHECK (a >= '0'::text)",
        "CHECK (a >= NULL::integer)",
        "CHECK (a >= (1 + 2)::integer)",
        "CHECK (a >= 9999999999999999999999999)",
        "CHECK (a >= abs(1))",
    ] {
        assert_eq!(
            proven_columns(unsafe_or_invalid),
            empty,
            "{unsafe_or_invalid}"
        );
    }
}
