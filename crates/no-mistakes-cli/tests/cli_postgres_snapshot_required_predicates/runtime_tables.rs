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
