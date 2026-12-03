use crate::statements::{
    extract_sql_statement_facts_with_policy, SqlLocationDemand, StatementPolicySources,
};

#[test]
fn review_round_2_bindings_isolate_nested_joins_ctes_and_natural_full_joins() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/review-round-2.sql"
    ));
    let facts = extract_sql_statement_facts_with_policy(
        sql,
        false,
        None,
        SqlLocationDemand::None,
        StatementPolicySources {
            collect_duplicate_keyed_lookups: true,
            collect_view_uses: true,
            ..Default::default()
        },
        false,
    );
    assert!(!facts.parse_failed);
    let at_line = |line: usize| {
        facts
            .view_uses
            .iter()
            .filter(|usage| usage.line == line)
            .collect::<Vec<_>>()
    };
    let q1_dep = at_line(3);
    assert_eq!(q1_dep.len(), 1);
    assert!(!q1_dep[0].proven_id);

    let q1_indep = at_line(10);
    assert_eq!(q1_indep.len(), 1);
    assert!(q1_indep[0].proven_id || !q1_indep[0].column_keys.is_empty());

    let q2_schema = at_line(18);
    assert_eq!(q2_schema.len(), 1);
    assert!(!q2_schema[0].proven_id);

    let q7_limit = at_line(47);
    assert!(!q7_limit[0].proven_id);

    let q7_unlimited = at_line(54);
    assert!(q7_unlimited[0].proven_id);

    let q8_wildcard_indep = at_line(63);
    assert!(q8_wildcard_indep[0].proven_id);

    let q8_wildcard_dep = at_line(70);
    assert!(!q8_wildcard_dep[0].proven_id);
}
