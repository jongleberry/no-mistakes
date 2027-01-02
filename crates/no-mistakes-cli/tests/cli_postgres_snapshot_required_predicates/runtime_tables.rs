use super::super::check_json_snapshot::assert_saved_fixture_report;
use super::{rules_path, RULE};

#[test]
fn postgres_required_predicates_runtime_tables_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "runtime-tables");
    let embedded = rules_path(RULE, "fixture", "runtime-tables-embedded");
    let cases = [
        ("sql", root.clone(), root.join(".no-mistakes.yml")),
        ("subquery", root.clone(), root.join("subquery.yml")),
        (
            "embedded",
            embedded.clone(),
            embedded.join(".no-mistakes.yml"),
        ),
        ("invalid", root.clone(), root.join("invalid.yml")),
    ];
    assert_saved_fixture_report(
        "postgres_required_predicates_runtime_tables",
        &cases,
        &[],
        &["--include-sql-verdicts"],
    );
}

#[test]
fn physical_subquery_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "physical-subquery");
    assert_saved_fixture_report(
        "postgres_required_predicates_physical_subquery",
        &[("physical", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &["--include-sql-verdicts"],
    );
}

#[test]
fn predicate_guarantees_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "predicate-guarantees");
    assert_saved_fixture_report(
        "postgres_required_predicates_guarantees",
        &[("embedded", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
}

#[test]
fn null_ownership_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "null-ownership");
    assert_saved_fixture_report(
        "postgres_required_predicates_null_ownership",
        &[("sql", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
}

#[test]
fn null_bindings_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "null-bindings");
    assert_saved_fixture_report(
        "postgres_required_predicates_null_bindings",
        &[("sql", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
}

#[test]
fn appended_fragments_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "appended-fragments");
    assert_saved_fixture_report(
        "postgres_required_predicates_appended_fragments",
        &[("embedded", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
}

#[test]
fn join_ownership_check_json_snapshot() {
    let cases = [
        "row-join",
        "nested-on",
        "nested-result",
        "nested-comparisons",
        "schema-peer",
        "schema-exact",
        "schema-declared",
    ]
    .map(|name| {
        let root = rules_path(RULE, "fixture", name);
        (name, root.clone(), root.join(".no-mistakes.yml"))
    });
    assert_saved_fixture_report(
        "postgres_required_predicates_join_ownership",
        &cases,
        &[],
        &[],
    );
}

#[test]
fn ranked_predicates_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "ranked");
    let result = assert_saved_fixture_report(
        "postgres_required_predicates_ranked",
        &[("sql", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let findings = result["sql"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 14);
    assert!(findings.iter().all(|finding| finding["rule"] == RULE));
}

#[test]
fn appended_owner_predicates_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "appended-owner");
    let result = assert_saved_fixture_report(
        "postgres_required_predicates_appended_owner",
        &[("guards", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let rules = result["guards"]["report"]["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 2);
    assert!(rules.iter().all(|finding| finding["line"] == 12));
}

#[test]
fn joined_guards_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "joined-guards");
    let result = assert_saved_fixture_report(
        "postgres_required_predicates_joined_guards",
        &[
            ("safe", root.clone(), root.join(".no-mistakes.yml")),
            ("split", root.clone(), root.join("split.yml")),
            ("unsafe", root.clone(), root.join("unsafe.yml")),
            ("absent", root.clone(), root.join("absent.yml")),
            ("fail", root.clone(), root.join("absent-fail.yml")),
            ("advice", root.clone(), root.join("embedded-absent.yml")),
            ("ignore", root.clone(), root.join("embedded-ignore.yml")),
            ("embedded", root.clone(), root.join("embedded.yml")),
        ],
        &[],
        &[],
    );
    assert_eq!(result["safe"]["exitCode"], 0);
    assert_eq!(result["split"]["exitCode"], 0);
    assert_eq!(result["unsafe"]["exitCode"], 1);
    assert_eq!(result["absent"]["exitCode"], 0);
    assert_eq!(
        result["advice"]["report"]["rules"],
        result["ignore"]["report"]["rules"]
    );
    assert_eq!(
        result["ignore"]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|finding| finding["line"].as_u64().unwrap())
            .collect::<Vec<_>>(),
        [14, 14, 23, 23]
    );
    assert_eq!(result["fail"]["exitCode"], 1);
}
