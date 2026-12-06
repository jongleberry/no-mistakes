use super::map_columns;
use sqlparser::ast::{SelectItem, SelectItemQualifiedWildcardKind, Statement, TableFactor};
use sqlparser::dialect::{Dialect, GenericDialect, SnowflakeDialect};
use sqlparser::parser::Parser;

#[test]
fn view_mapping_declines_non_column_wildcards_and_multi_column_aliases() {
    let wildcard = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-table-shape/fixture/count-owners/view-mapping-expression-wildcard.sql"
    ));
    let aliases = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-table-shape/fixture/count-owners/view-mapping-multiple-aliases.sql"
    ));
    let cases: [(&dyn Dialect, &str); 2] = [
        (&SnowflakeDialect {}, wildcard),
        (&GenericDialect {}, aliases),
    ];
    for (dialect, sql) in cases {
        let statements = Parser::parse_sql(dialect, sql).unwrap();
        let [Statement::Query(query)] = statements.as_slice() else {
            panic!("expected a saved SELECT");
        };
        let select = query.body.as_select().unwrap();
        let TableFactor::Table { name, .. } = &select.from[0].relation else {
            panic!("expected a physical source");
        };
        assert!(matches!(
            &select.projection[0],
            SelectItem::QualifiedWildcard(SelectItemQualifiedWildcardKind::Expr(_), _)
                | SelectItem::ExprWithAliases { .. }
        ));
        assert!(map_columns(&select.projection, &["live_count".into()], "p", name, true).is_none());
    }
}
