use super::map_columns;
use no_mistakes_postgres_sql::parse_postgres_sql;
use sqlparser::ast::{Statement, TableFactor};

#[test]
fn view_mapping_uses_production_postgresql_inputs() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-table-shape/fixture/count-owners/view-mapping-postgresql.sql"
    ));
    let statements = parse_postgres_sql(sql).unwrap();
    let [Statement::Query(other_wildcard), Statement::Query(three_part_wildcard), Statement::Query(mapped)] =
        statements.as_slice()
    else {
        panic!("expected 3 PostgreSQL SELECT statements");
    };

    for (query, qualifier, has_alias) in [
        (other_wildcard, "p", true),
        (three_part_wildcard, "projects", false),
    ] {
        let select = query.body.as_select().unwrap();
        let TableFactor::Table { name, .. } = &select.from[0].relation else {
            panic!("expected a physical source");
        };
        assert!(map_columns(
            &select.projection,
            &["live_count".into()],
            qualifier,
            name,
            has_alias
        )
        .is_none());
    }

    let select = mapped.body.as_select().unwrap();
    let TableFactor::Table { name, .. } = &select.from[0].relation else {
        panic!("expected a physical source");
    };
    assert_eq!(
        map_columns(&select.projection, &["total".into()], "p", name, true),
        Some(vec!["live_count".to_string()])
    );
}
