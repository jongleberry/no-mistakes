use super::{facts, fixture};
use crate::source::*;

#[test]
fn bare_end_labels_preserve_atomic_ownership_and_case_closers() {
    let sql = fixture("wrapper-bare-end-alias.sql");
    let result = facts("wrapper-bare-end-alias.sql");
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert_eq!(result.statements.len(), 12);
    for (index, following) in [(0, 2), (2, 3), (4, 4), (6, 0), (8, 5), (10, -1)] {
        let statement = &result.statements[index];
        let PostgresSqlStatementKind::CreateFunction { function } = &statement.facts else {
            panic!("function expected")
        };
        assert!(statement.sql.ends_with("END;"));
        let body = function.body_sql.as_ref().unwrap();
        assert!(body.starts_with("BEGIN ATOMIC"));
        assert!(body.ends_with("END"));
        let span = function.wrapper.span.as_ref().unwrap();
        assert_eq!(span, &statement.span);
        assert_eq!(statement.sql, sql[span.start.offset..span.end.offset]);
        assert_eq!(
            body,
            statement.sql[statement.sql.find("BEGIN ATOMIC").unwrap()..]
                .strip_suffix(';')
                .unwrap()
        );
        if following > 0 {
            assert_eq!(
                function.wrapper.statements.last().unwrap().sql,
                format!("SELECT {following};")
            );
        } else if following == 0 {
            assert!(
                function.wrapper.complete,
                "{:?}",
                function.wrapper.diagnostics
            );
            assert_eq!(function.wrapper.statements.len(), 6);
        } else {
            assert!(!function.wrapper.complete);
            assert!(!function.wrapper.diagnostics.is_empty());
        }
        for child in &function.wrapper.statements {
            assert_eq!(
                child.sql,
                sql[child.span.start.offset..child.span.end.offset]
            );
        }
    }
    let PostgresSqlStatementKind::CreateFunction { function } = &result.statements[0].facts else {
        unreachable!()
    };
    // Native rejection remains explicit; a label must never fake a complete body.
    assert!(!function.wrapper.complete);
    assert!(!function.wrapper.diagnostics.is_empty());
    assert!(function
        .body_sql
        .as_ref()
        .unwrap()
        .contains("end FROM source;"));
    for (index, query) in [(1, 101), (3, 102), (5, 103), (7, 104), (9, 105), (11, 106)] {
        assert_eq!(result.statements[index].sql, format!("SELECT {query};"));
    }
    for statement in &result.statements {
        assert_eq!(
            statement.sql,
            sql[statement.span.start.offset..statement.span.end.offset]
        );
    }
}

#[test]
fn nested_case_expressions_preserve_atomic_body_and_following_child() {
    for name in [
        "wrapper-nested-case.sql",
        "wrapper-case-like.sql",
        "wrapper-case-similar-to.sql",
    ] {
        assert_atomic_case_body(name);
    }
}

#[test]
fn case_operands_preserve_atomic_body_and_truncate_child() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-sql-statement-policy/fixture/atomic-case",
        "/migrations/case_operands.sql"
    ));
    let result = parse_postgres_source(&PostgresSqlSource {
        sql: sql.into(),
        file_name: None,
    });
    let bodies: Vec<_> = result
        .statements
        .iter()
        .filter_map(|statement| match &statement.facts {
            PostgresSqlStatementKind::CreateFunction { function } => Some((
                function.wrapper.span.as_ref().unwrap().end.line,
                function
                    .wrapper
                    .statements
                    .last()
                    .map(|child| (child.span.start.line, child.sql.as_str())),
            )),
            _ => None,
        })
        .collect();
    assert_eq!(
        bodies,
        [
            (6, Some((5, "TRUNCATE symmetric_target;"))),
            (13, Some((12, "TRUNCATE asymmetric_target;"))),
            (20, Some((19, "TRUNCATE variadic_target;"))),
        ]
    );
}

fn assert_atomic_case_body(name: &str) {
    let sql = fixture(name);
    let result = facts(name);
    let [statement] = result.statements.as_slice() else {
        panic!("expected one routine: {:?}", result.statements);
    };
    let PostgresSqlStatementKind::CreateFunction { function } = &statement.facts else {
        panic!("expected a routine: {:?}", statement.facts);
    };
    let span = function.wrapper.span.as_ref().unwrap();
    assert_eq!(&sql[span.start.offset..span.end.offset], sql.trim_end());
    assert_eq!(function.wrapper.statements.len(), 2);
    assert_eq!(function.wrapper.statements[1].sql, "SELECT 42;");
}
