use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_rules::column_check_constraints::{
    compile, evaluate, Compiled, Options, RULE_ID,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::collections::BTreeSet;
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

fn fixture_dir(scenario: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-column-check-constraints/fixture")
        .join(scenario)
}

fn config_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-column-check-constraints/configs")
        .join(format!("{name}.yml"))
}

fn compile_config(name: &str) -> anyhow::Result<(Options, Compiled)> {
    let raw = std::fs::read_to_string(config_path(name))?;
    let doc: RuleDoc = serde_yaml::from_str(&raw)?;
    let rule = &doc.rules[0];
    let mut raw_options = rule.options.clone();
    if raw_options["schemaCatalogPath"].is_null() {
        raw_options["schemaCatalogPath"] = "schema.json".into();
    }
    let options: Options = serde_yaml::from_value(raw_options)?;
    let compiled = compile(&options, rule.message.clone())?;
    Ok((options, compiled))
}

fn run_case(scenario: &str, config: &str) -> Vec<RuleFinding> {
    let (options, compiled) = compile_config(config).unwrap();
    let json =
        std::fs::read_to_string(fixture_dir(scenario).join(&options.schema_catalog_path)).unwrap();
    let catalog = SchemaCatalog::from_json(&json).unwrap();
    evaluate(&compiled, &catalog, &options.schema_catalog_path)
}

#[test]
fn fail_catalog_keeps_safe_and_unsafe_controls_and_quotes_mixed_case_sql() {
    let findings = run_case("fail", "catalog");
    let targets: BTreeSet<&str> = findings
        .iter()
        .map(|finding| {
            assert_eq!(finding.rule, RULE_ID);
            finding.target.as_deref().unwrap()
        })
        .collect();
    for safe in [
        "ge_count",
        "reverse_count",
        "gt_count",
        "and_count",
        "nested_count",
        "quoted_count",
        "upper_count",
        "no_inherit_count",
        "catalog_gt_count",
        "catalog_reverse_count",
        "CASE_count",
        "text_count",
        "eq_count",
        "positive_count",
        "strict_count",
        "reverse_strict_count",
        "constant_count",
        "null_count",
    ] {
        assert!(
            !targets.contains(format!("column:metrics.{safe}").as_str()),
            "{safe}"
        );
    }
    for reported in [
        "missing_count",
        "or_count",
        "not_count",
        "wrong_count",
        "negative_count",
        "unvalidated_count",
        "cast_count",
        "case_count",
        "broken_count",
        "small_count",
        "big_count",
        "alias_count",
        "int_count",
        "wrong_case_count",
        "malformed_count",
        "trailing_count",
        "not_enforced_count",
        "invalid_token_count",
        "not_check_count",
        "string_count",
        "function_count",
        "overflow_count",
        "text_cast_count",
        "Needs_count",
        "negative_equal_count",
        "weak_strict_count",
        "weak_reverse_count",
    ] {
        assert!(
            targets.contains(format!("column:metrics.{reported}").as_str()),
            "{reported}"
        );
    }
    assert_eq!(findings.len(), 27);
    let quoted = findings
        .iter()
        .find(|finding| finding.target.as_deref() == Some("column:metrics.Needs_count"))
        .unwrap();
    assert!(quoted.message.contains(r#"CHECK ("Needs_count" >= 0)"#));
    assert!(quoted.line > 0);
}

#[test]
fn pass_catalog_aliases_custom_message_and_different_pattern_behave_as_configured() {
    assert!(run_case("pass", "catalog").is_empty());
    let different = run_case("fail", "different-pattern");
    assert_eq!(different.len(), 1);
    assert_eq!(
        different[0].target.as_deref(),
        Some("column:metrics.ignored")
    );
    assert_eq!(run_case("fail", "aliases").len(), 27);

    let custom = run_case("fail", "custom");
    assert_eq!(custom.len(), 27);
    assert!(custom
        .iter()
        .all(|finding| finding.message.contains("Add a schema lower bound.")));
}

#[test]
fn disjunctions_require_every_disjunct_to_reject_negatives() {
    let findings = run_case("disjunctions", "catalog");
    let targets: BTreeSet<&str> = findings
        .iter()
        .map(|finding| finding.target.as_deref().unwrap())
        .collect();
    let expected = [
        "nested_unsafe_count",
        "nonnull_count",
        "unknown_count",
        "unsafe_count",
        "unvalidated_or_count",
        "weak_or_count",
        "wrong_null_count",
    ]
    .map(|name| format!("column:metrics.{name}"));
    assert_eq!(targets, expected.iter().map(String::as_str).collect());
}

#[test]
fn allow_matching_handles_quoted_mixed_case_dotted_ambiguous_and_stale_entries() {
    assert_eq!(run_case("fail", "allow").len(), 26);
    assert_eq!(run_case("fail", "quoted-allow").len(), 26);
    assert_eq!(run_case("mixed-case", "catalog").len(), 2);
    assert!(run_case("mixed-case", "mixed-case-allow").is_empty());

    let stale = run_case("fail", "stale-allow");
    assert_eq!(stale.len(), 28);
    assert!(stale.iter().any(|finding| {
        finding.message.contains(
            "stale postgres-column-check-constraints allow entry: column:metrics.ge_count",
        )
    }));

    let dotted = run_case("dotted-allow", "dotted-allow");
    assert_eq!(dotted.len(), 1);
    assert_eq!(
        dotted[0].target.as_deref(),
        Some("column:orders.amount.count")
    );
    let trailing = run_case("dotted-allow", "trailing-dot-allow");
    assert_eq!(trailing.len(), 1);
    assert_eq!(
        trailing[0].target.as_deref(),
        Some("column:orders.new.total.")
    );
    assert!(run_case("dotted-allow", "both-dotted-allow").is_empty());
    assert!(compile_config("duplicate-trailing-dot-allow")
        .err()
        .unwrap()
        .to_string()
        .contains("duplicate entry column:orders.legacy.total."));
    assert!(run_case("ambiguous-allow", "ambiguous-allow")
        .iter()
        .any(|finding| finding
            .message
            .contains("stale postgres-column-check-constraints allow entry")));
    assert!(run_case("wrong-case-allow", "wrong-case-allow")
        .iter()
        .any(|finding| finding
            .message
            .contains("stale postgres-column-check-constraints allow entry")));
}

#[test]
fn bad_configs_fail_during_option_parsing_or_compilation() {
    for (name, expected) in [
        ("bad-type", "unsupported integer type"),
        ("bad-predicate", "non-negative"),
        ("bad-reason", "needs a reason"),
        ("invalid-allow", "table.column"),
        ("duplicate-allow", "duplicate"),
        ("bad-mode", "unknown field"),
        ("bad-glob", "invalid glob"),
        ("empty-pattern", "pattern and types must be nonempty"),
        ("empty-types", "pattern and types must be nonempty"),
    ] {
        let error = compile_config(name).err().unwrap().to_string();
        assert!(error.contains(expected), "{name}: {error}");
    }
}
