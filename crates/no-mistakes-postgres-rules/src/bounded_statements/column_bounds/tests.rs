use super::{ColumnBound, ColumnBounds, SchemaCatalog};
use crate::bounded_statements::{evaluate, test_support::fixture_root, view_bounds::ViewBounds};
use no_mistakes_postgres_engine::extract_sql_statement_facts;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Options {
    column_bounds: BTreeMap<String, ColumnBound>,
}

fn catalog_at(path: &Path) -> SchemaCatalog {
    SchemaCatalog::from_json(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn catalog() -> SchemaCatalog {
    catalog_at(&fixture_root().join("schema.json"))
}

#[test]
fn declared_keys_share_unique_key_caller_bound_proofs() {
    let catalog = catalog();
    let options: Options =
        serde_yaml::from_str("columnBounds: {orders.account_id: {reason: finite account scope}}")
            .unwrap();
    let views = ViewBounds::default();
    let mut declared = ViewBounds::default();
    declared.keys = ColumnBounds::compile(&options.column_bounds, &catalog).unwrap();
    let sql = std::fs::read_to_string(fixture_root().join("column-policy/sql/column-bounds.sql"))
        .unwrap();
    let facts = extract_sql_statement_facts(&sql);
    assert!(!facts.parse_failed);
    assert_eq!(facts.bounds.len(), 10);
    let count = |views: &ViewBounds| {
        facts
            .bounds
            .iter()
            .map(|fact| evaluate::offenders_with_views(fact, &catalog, views).len())
            .collect::<Vec<_>>()
    };
    assert_eq!(count(&views), [1, 1, 1, 1, 1, 2, 1, 2, 1, 1]);
    assert_eq!(count(&declared), [0, 0, 0, 0, 1, 2, 1, 2, 1, 1]);
}

#[test]
fn column_bounds_validate_catalog_identity_columns_and_reasons() {
    let catalog = catalog();
    for (yaml, expected) in [
        ("columnBounds: {orders.account_id: {reason: ' '}}", "needs a reason"),
        ("columnBounds: {orders: {reason: reviewed}}", "must name table.column"),
        ("columnBounds: {'orders.1': {reason: reviewed}}", "must name table.column"),
        ("columnBounds: {'orders.account_id trailing': {reason: reviewed}}", "must name table.column"),
        ("columnBounds: {'orders.\"': {reason: reviewed}}", "must name table.column"),
        ("columnBounds: {missing.id: {reason: reviewed}}", "catalog table"),
        ("columnBounds: {orders.missing: {reason: reviewed}}", "catalog column"),
        ("columnBounds: {orders.account_id: {reason: reviewed}, public.orders.account_id: {reason: reviewed}}", "duplicate catalog column"),
    ] {
        let options: Options = serde_yaml::from_str(yaml).unwrap();
        let error = ColumnBounds::compile(&options.column_bounds, &catalog).err().unwrap().to_string();
        assert!(error.contains(expected), "{error}");
    }
    assert!(serde_yaml::from_str::<Options>("columnBounds: {orders.account_id: {}}").is_err());
}

#[test]
fn declared_keys_preserve_quoted_and_qualified_catalog_identity() {
    let root = fixture_root().join("column-policy");
    let catalog = catalog_at(&root.join("schema-column-bounds.json"));
    let options: Options = serde_yaml::from_str(
        "columnBounds: {'public.orders.account_id': {reason: scoped}, '\"Mixed.Table\".\"Owner Id\"': {reason: scoped}}",
    ).unwrap();
    let declared = ColumnBounds::compile(&options.column_bounds, &catalog).unwrap();
    assert_eq!(
        declared.columns("public.orders").collect::<Vec<_>>(),
        ["account_id"]
    );
    assert_eq!(
        declared.columns("\"Mixed.Table\"").collect::<Vec<_>>(),
        ["Owner Id"]
    );
    let options: Options =
        serde_yaml::from_str("columnBounds: {orders.account_id: {reason: scoped}}").unwrap();
    assert!(ColumnBounds::compile(&options.column_bounds, &catalog)
        .err()
        .unwrap()
        .to_string()
        .contains("catalog table"));
}

#[test]
fn declared_column_bounds_a_composite_unique_prefix_only() {
    let root = fixture_root().join("column-policy");
    let catalog = catalog_at(&root.join("schema-column-bounds.json"));
    let options: Options = serde_yaml::from_str(
        "columnBounds: {memberships.account_id: {reason: bounded memberships}}",
    )
    .unwrap();
    let mut declared = ViewBounds::default();
    declared.keys = ColumnBounds::compile(&options.column_bounds, &catalog).unwrap();
    let sql = std::fs::read_to_string(root.join("sql/column-bounds-composite-prefix.sql")).unwrap();
    let facts = extract_sql_statement_facts(&sql);
    assert!(!facts.parse_failed);
    let count = |views: &ViewBounds| {
        facts
            .bounds
            .iter()
            .map(|fact| evaluate::offenders_with_views(fact, &catalog, views).len())
            .collect::<Vec<_>>()
    };
    assert_eq!(count(&ViewBounds::default()), [1, 1, 0]);
    assert_eq!(count(&declared), [0, 1, 0]);
}

#[test]
fn correlated_declared_columns_require_a_known_lateral_driver() {
    let catalog = catalog();
    let options: Options = serde_yaml::from_str(
        "columnBounds: {orders.account_id: {reason: bounded orders per account}}",
    )
    .unwrap();
    let mut declared = ViewBounds::default();
    declared.keys = ColumnBounds::compile(&options.column_bounds, &catalog).unwrap();
    let sql = std::fs::read_to_string(
        fixture_root().join("column-policy/sql/column-bounds-correlated.sql"),
    )
    .unwrap();
    let facts = extract_sql_statement_facts(&sql);
    assert!(!facts.parse_failed);
    let count = |views: &ViewBounds| {
        facts
            .bounds
            .iter()
            .map(|fact| evaluate::offenders_with_views(fact, &catalog, views).len())
            .collect::<Vec<_>>()
    };
    assert_eq!(count(&ViewBounds::default()), [1, 2, 1, 1, 0]);
    assert_eq!(count(&declared), [0, 1, 1, 1, 0]);
}

#[test]
fn region_column_bound_names_must_be_table_column_idents() {
    let catalog = catalog();
    let root = fixture_root().join("column-bound-regions");
    for name in ["star.yml", "orders-count.yml", "count-id.yml", "blank.yml"] {
        let yaml = std::fs::read_to_string(root.join(name)).unwrap();
        let options: Options = serde_yaml::from_str(&yaml).unwrap();
        let error = ColumnBounds::compile(&options.column_bounds, &catalog)
            .err()
            .unwrap()
            .to_string();
        assert!(error.contains("must name table.column"), "{name}: {error}");
    }
}

#[test]
fn column_bounds_skip_only_a_single_omitted_table() {
    use no_mistakes_postgres_engine::catalog::supplement::static_query_projection;
    use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};
    let sql =
        std::fs::read_to_string(fixture_root().join("column-policy/scoped-replay.sql")).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_migration_files(&[&facts]);
    let catalog = static_query_projection(
        &state,
        None,
        [
            ("public".into(), "books".into()),
            ("public".into(), "albums".into()),
        ]
        .into(),
    )
    .unwrap();
    let compile = |name: &str| {
        ColumnBounds::compile(
            &[(
                name.to_owned(),
                ColumnBound {
                    reason: "finite shelf inventory".into(),
                    proof: None,
                },
            )]
            .into(),
            &catalog,
        )
    };
    assert!(compile("books.shelf_id").is_err());
    for omitted in ["public.books.shelf_id", "albums.owner_id"] {
        assert!(compile(omitted).unwrap().0.is_empty(), "{omitted}");
    }
    let declared = compile("archive.books.shelf_id").unwrap();
    assert_eq!(
        declared.columns("archive.books").collect::<Vec<_>>(),
        ["shelf_id"]
    );
}
