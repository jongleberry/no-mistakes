macro_rules! fixture_input {
    ($name:literal) => {
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/unit-fixture/",
            $name
        ))
    };
}
use no_mistakes_postgres_engine::statements::{
    extract_sql_statement_facts_with_policy, SqlDuplicateKeyedLookupFact, SqlLocationDemand,
    StatementPolicySources,
};
fn collect(sql: &str) -> Vec<SqlDuplicateKeyedLookupFact> {
    let policy = StatementPolicySources {
        collect_duplicate_keyed_lookups: true,
        ..Default::default()
    };
    let facts = extract_sql_statement_facts_with_policy(
        sql,
        false,
        None,
        SqlLocationDemand::None,
        policy,
        false,
    );
    assert!(!facts.parse_failed);
    let expected = if facts.duplicate_keyed_lookups.is_empty() {
        no_mistakes_postgres_engine::SqlVerdictStatus::ProvenClear
    } else {
        no_mistakes_postgres_engine::SqlVerdictStatus::Violation
    };
    assert_eq!(super::judge(&facts).status, expected);
    facts.duplicate_keyed_lookups
}

#[test]
fn detects_duplicate_scalar_subqueries_on_same_key() {
    let facts = collect(fixture_input!("scalar.sql"));
    assert_eq!(facts.len(), 1);
    assert_eq!(facts[0].relation, "accounts");
    assert_eq!(facts[0].first_line, 3);
    assert_eq!(facts[0].line, 4);
}

#[test]
fn detects_duplicate_joins_with_different_aliases_and_reversed_operands() {
    let facts = collect(fixture_input!("joins.sql"));
    assert_eq!(facts.len(), 1);
    assert_eq!(facts[0].relation, "accounts");
    assert_eq!(facts[0].first_line, 3);
    assert_eq!(facts[0].line, 4);
}

#[test]
fn detects_join_plus_scalar_subquery_and_equivalent_casts() {
    let facts = collect(fixture_input!("equivalent-casts.sql"));
    assert_eq!(facts.len(), 1);
    assert_eq!(facts[0].relation, "profiles");
}

#[test]
fn detects_join_using_duplicate() {
    let facts = collect(fixture_input!("using.sql"));
    assert_eq!(facts.len(), 1);
    assert_eq!(facts[0].relation, "accounts");
}

#[test]
fn ignores_distinct_keys_casts_and_residual_filters() {
    let sql = fixture_input!("different-keys.sql");
    assert!(collect(sql).is_empty());
}

#[test]
fn ignores_correlated_aggregates_exists_case_arms_and_volatile_keys() {
    let sql = fixture_input!("correlated.sql");
    assert!(collect(sql).is_empty());
}

#[test]
fn detects_duplicate_lookups_in_cte_update_and_delete() {
    let sql = fixture_input!("cte.sql");
    let facts = collect(sql);
    assert_eq!(facts.len(), 3);
}

#[test]
fn detects_duplicate_lookups_in_with_dml_modifying_ctes_and_merge() {
    let sql = fixture_input!("merge.sql");
    let facts = collect(sql);
    assert_eq!(facts.len(), 3);
}

#[test]
fn detects_values_group_by_chained_using_join_on_case_arm_and_merge_predicates() {
    let sql = fixture_input!("expressions.sql");
    let facts = collect(sql);
    assert_eq!(facts.len(), 8);
}

#[test]
fn excludes_unvetted_functions_quoted_types_distinct_limits_column_aliases_and_json_aggs() {
    let sql = fixture_input!("excluded.sql");
    assert!(collect(sql).is_empty());
}
