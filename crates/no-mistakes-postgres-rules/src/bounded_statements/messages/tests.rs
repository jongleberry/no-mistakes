use super::{finding, message, offender_message, unverified_column_bounds_message};
use crate::bounded_statements::column_bounds::ColumnBound;
use crate::bounded_statements::evaluate::{offenders_with_views, Offender};
use crate::bounded_statements::view_bounds::ViewBounds;
use no_mistakes_postgres_engine::{
    extract_sql_statement_facts, CatalogObjectRef, SchemaCatalog, SqlBoundKind,
};
use std::collections::BTreeMap;

#[test]
fn message_formats_table_view_complete_set_body_and_domain_over() {
    let view = message(
        SqlBoundKind::Select,
        "v_orders",
        &CatalogObjectRef::View("v_orders".into()),
    );
    assert!(view.contains("from view v_orders"), "{view}");
    assert!(message(
        SqlBoundKind::Select,
        "orders",
        &CatalogObjectRef::Table("orders".into())
    )
    .contains("SELECT can return every row of orders"));
    assert!(message(
        SqlBoundKind::Update,
        "orders",
        &CatalogObjectRef::Table("orders".into())
    )
    .contains("UPDATE can change every row of orders"));
    assert!(message(
        SqlBoundKind::Delete,
        "orders",
        &CatalogObjectRef::Table("orders".into())
    )
    .contains("DELETE can remove every row of orders"));

    let facts = extract_sql_statement_facts("SELECT id FROM orders;");
    let mut bound = facts.bounds[0].clone();
    let catalog = SchemaCatalog::from_json(include_str!(
        "../../../../../test-cases/rules/postgres-bounded-statements/fixture/schema.json"
    ))
    .unwrap();
    let mut offender: Offender = offenders_with_views(&bound, &catalog, &ViewBounds::default())
        .into_iter()
        .next()
        .unwrap();
    offender.domain_over = Some(250);
    let over = offender_message(&bound, &offender, Some(100));
    assert!(
        over.contains("unique-key domain product is 250, above maxDomainRows 100"),
        "{over}"
    );

    bound.body = Some("CTE `recent`".into());
    let body = offender_message(&bound, &offender, None);
    assert!(body.contains("CTE `recent` can build an unbounded candidate pool from orders"));

    bound.body = None;
    bound.kind = SqlBoundKind::Delete;
    offender.complete_set_input = true;
    assert!(offender_message(&bound, &offender, None).starts_with("DELETE can read unbounded rows"));
    bound.kind = SqlBoundKind::Update;
    assert!(offender_message(&bound, &offender, None).starts_with("UPDATE can read unbounded rows"));

    let built = finding("q.sql", 3, "msg", "table:orders");
    assert_eq!(built.message, "q.sql:3: msg");
    assert_eq!(built.target.as_deref(), Some("table:orders"));
}

#[test]
fn unverified_column_bounds_lists_only_unproven_entries() {
    let mut map: BTreeMap<String, ColumnBound> =
        serde_yaml::from_str("orders.account_id: { reason: 'bounded per tenant' }\n").unwrap();
    let msg = unverified_column_bounds_message(&map).unwrap();
    assert_eq!(
        msg,
        "1 columnBounds entries rely on their written reason: orders.account_id"
    );
    map.clear();
    assert!(unverified_column_bounds_message(&map).is_none());
}
