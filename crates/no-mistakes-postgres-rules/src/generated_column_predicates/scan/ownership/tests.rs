use super::*;
use std::collections::BTreeSet;

#[test]
fn explicit_search_path_keeps_bare_base_table_name() {
    let mut columns = ColumnIndex::default();
    columns
        .columns
        .insert("orders".into(), BTreeSet::from(["id".into()]));
    let search_path = SqlCreationNamespace::Ordered(vec!["audit".into()]);
    assert!(matches!(
        resolve("orders", &columns, None, Some(&search_path)),
        Resolved::Found(key, _) if key == "orders"
    ));
}

#[test]
fn unresolved_search_path_rejects_unqualified_lookup_but_keeps_qualified() {
    let mut columns = ColumnIndex::default();
    columns
        .columns
        .insert("items".into(), BTreeSet::from(["id".into()]));
    columns
        .columns
        .insert("pg_temp.items".into(), BTreeSet::from(["id".into()]));
    let unresolved = SqlCreationNamespace::Unresolved;
    assert!(matches!(
        resolve("items", &columns, None, Some(&unresolved)),
        Resolved::Unresolved
    ));
    assert!(matches!(
        resolve("pg_temp.items", &columns, None, Some(&unresolved)),
        Resolved::Found(key, _) if key == "pg_temp.items"
    ));
}

#[test]
fn unresolved_candidate_tables_and_incomplete_joins_are_distinguished() {
    let mut columns = ColumnIndex::default();
    columns
        .columns
        .insert("orders".into(), BTreeSet::from(["created_at".into()]));
    let use_ = SqlColumnUseFact {
        table: String::new(),
        column: "created_at".into(),
        candidate_tables: Some(vec!["orders".into(), "missing".into()]),
        clause: SqlColumnClause::Join,
        line: 4,
        position_column: 1,
    };
    assert!(matches!(
        owner_active(&use_, &columns, None, None),
        OwnerLookup::Missing
    ));
    let unresolved = SqlCreationNamespace::Unresolved;
    assert!(matches!(
        owner_active(&use_, &columns, None, Some(&unresolved)),
        OwnerLookup::Unresolved(ref target) if target == "orders, missing"
    ));
    let tracked = vec![Tracked {
        table: "public.orders".into(),
        identity: "public.orders".into(),
        unique_owner: None,
        column: "created_at".into(),
        source: "id".into(),
        function: Some("uuid_extract_timestamp".into()),
    }];
    assert!(has_tracked_candidate(
        &use_,
        "orders, missing",
        &tracked,
        None
    ));
    let qualified_miss = SqlColumnUseFact {
        candidate_tables: Some(vec!["audit.orders".into(), "customers".into()]),
        ..use_.clone()
    };
    assert!(!has_tracked_candidate(
        &qualified_miss,
        "audit.orders, customers",
        &tracked,
        None
    ));
    let qualified_hit = SqlColumnUseFact {
        candidate_tables: Some(vec!["public.orders".into(), "customers".into()]),
        ..use_.clone()
    };
    assert!(has_tracked_candidate(
        &qualified_hit,
        "public.orders, customers",
        &tracked,
        None
    ));
    let no_candidates = SqlColumnUseFact {
        candidate_tables: None,
        ..use_
    };
    assert!(!has_tracked_candidate(
        &no_candidates,
        "orders",
        &tracked,
        None
    ));
    let profile = no_mistakes_postgres_engine::EmbeddedSqlOptions::default();
    let join_advisory = super::super::messages::unresolved_search_path_advisory(
        &profile,
        "q.sql",
        predicate_sql!("advisory.sql"),
        1,
        SqlColumnClause::Join,
        "orders",
        "created_at",
    );
    assert_eq!(join_advisory.subcheck, "join");
    let order_advisory = super::super::messages::unresolved_search_path_advisory(
        &profile,
        "q.sql",
        predicate_sql!("advisory.sql"),
        2,
        SqlColumnClause::OrderBy,
        "orders",
        "created_at",
    );
    assert_eq!(order_advisory.subcheck, "order-by");
}
