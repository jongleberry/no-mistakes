use super::column_element;
use no_mistakes_postgres_engine::{PartitionKeyElement, SqlRelationPredicateFact};
use std::collections::BTreeSet;

#[test]
fn expression_partition_elements_are_not_required_columns() {
    assert_eq!(
        column_element(&PartitionKeyElement::Expression(
            "date_trunc('day', created_at)".into()
        )),
        None
    );
    assert_eq!(
        column_element(&PartitionKeyElement::Column("account_id".into())),
        Some("account_id")
    );
}

#[test]
fn a_missing_catalog_adds_no_partition_findings() {
    let opts = crate::required_predicates::tests::compile_options(
        &serde_yaml::from_str("partitionKeys: require\nschemaCatalogPath: schema.json\n").unwrap(),
    )
    .unwrap();
    let relation = SqlRelationPredicateFact {
        table: "events".into(),
        alias: None,
        column_aliases: Vec::new(),
        null_columns: Vec::new(),
        constrained_columns: Vec::new(),
        unqualified_columns: Vec::new(),
        pending_comparisons: Vec::new(),
        join_scoped_columns: Vec::new(),
        null_join_columns: None,
        join_alias_columns: None,
        inner_scope_predicates: None,
        uncertain_unqualified_columns: Vec::new(),
        line: 1,
    };
    let evidence = super::super::columns::EffectiveColumns {
        present: BTreeSet::new(),
        uncertain: BTreeSet::new(),
        unresolved_alias: false,
    };
    assert!(super::partition_columns(
        "query.sql",
        &relation,
        "SELECT",
        &opts,
        None,
        &evidence,
        &no_mistakes_rule_kernel::allow_usage::AllowUsage::new(0),
    )
    .is_empty());
}
