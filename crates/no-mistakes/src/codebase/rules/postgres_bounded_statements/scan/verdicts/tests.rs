use crate::codebase::postgres::statements::{SqlBoundItem, SqlBoundItemKind, SqlBoundQuery};
use crate::codebase::postgres::SchemaCatalog;

#[test]
fn values_and_opaque_items_are_not_unknown_relations() {
    let query = SqlBoundQuery {
        items: vec![
            SqlBoundItem::new(SqlBoundItemKind::Other, None, (1, 1)),
            SqlBoundItem::new(SqlBoundItemKind::Opaque, None, (1, 8)),
        ],
        ..Default::default()
    };
    assert!(!super::has_unknown_relation(
        &query,
        &SchemaCatalog::default(),
        &super::super::super::view_bounds::ViewBounds::default(),
    ));
}

#[test]
fn builtin_catalog_relation_is_known_for_bounded_select() {
    let sql = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-cases/rules/postgres-bounded-statements/fixture/catalog-resolution/sql/builtin-verdict.sql"));
    let statement = crate::codebase::postgres::extract_sql_statement_facts(sql);
    let catalog = SchemaCatalog::default();
    let views = super::super::super::view_bounds::ViewBounds::default();
    let bounds = crate::codebase::postgres::project_sql_bounds(&statement, &catalog);
    assert_eq!(bounds.len(), 1);
    assert!(!super::has_unknown_relation(
        &bounds[0].query,
        &catalog,
        &views
    ));
}
