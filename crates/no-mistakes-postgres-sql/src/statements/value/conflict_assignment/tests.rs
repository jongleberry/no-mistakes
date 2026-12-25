//! Value rows and self-references that the saved fixtures do not spell.
use super::{row_item, without_self};
use crate::statement_facts::SqlValueForm;
use sqlparser::ast::Expr;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;

fn expr(sql: &str) -> Expr {
    Parser::new(&PostgreSqlDialect {})
        .try_with_sql(sql)
        .and_then(|mut parser| parser.parse_expr())
        .unwrap()
}

#[test]
fn only_a_row_of_the_same_width_is_split() {
    for sql in ["(1, 2)", "((1, 2))", "ROW(1, 2)", "row(1, 2)"] {
        assert!(row_item(&expr(sql), 1, 2).is_some(), "{sql}");
    }
    for sql in [
        "(1, 2, 3)",
        "ROW(1, 2, 3)",
        "ROW(*, 2)",
        "coalesce(1, 2)",
        "\"row\"(1, 2)",
        "1",
    ] {
        assert!(row_item(&expr(sql), 0, 2).is_none(), "{sql}");
    }
}

#[test]
fn a_part_assigned_from_its_column_is_not_a_self_reference() {
    let own = SqlValueForm::SelfRef {
        column: "A".to_string(),
    };
    let args = vec![own.clone(), SqlValueForm::Literal];
    let cleared = vec![SqlValueForm::Other, SqlValueForm::Literal];
    let wraps: [fn(Vec<SqlValueForm>) -> SqlValueForm; 3] = [
        |args| SqlValueForm::Coalesce { args },
        |args| SqlValueForm::Greatest { args },
        |args| SqlValueForm::Least { args },
    ];
    for wrap in wraps {
        assert_eq!(without_self(wrap(args.clone()), "a"), wrap(cleared.clone()));
    }
    assert_eq!(without_self(own.clone(), "b"), own);
}
