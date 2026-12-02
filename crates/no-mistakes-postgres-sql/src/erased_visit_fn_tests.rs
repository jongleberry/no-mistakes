//! The erased closure walkers must match sqlparser's own.

use crate::erased_visit_fn;
use sqlparser::ast::{Expr, Statement};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;
use std::ops::ControlFlow;

const SQL: &str = include_str!("../../../fixtures/postgres/erased-visit/walk.sql");

fn statements() -> Vec<Statement> {
    Parser::parse_sql(&PostgreSqlDialect {}, SQL).expect("fixture parses")
}

fn first_n(seen: &mut Vec<String>, expr: &Expr) -> ControlFlow<String> {
    seen.push(expr.to_string());
    if seen.len() == 25 {
        ControlFlow::Break(expr.to_string())
    } else {
        ControlFlow::Continue(())
    }
}

#[test]
fn closure_walkers_match_sqlparser() {
    let statements = statements();
    let (mut direct, mut erased) = (Vec::new(), Vec::new());
    let direct_flow = sqlparser::ast::visit_expressions(&statements, |e| first_n(&mut direct, e));
    let erased_flow = erased_visit_fn::visit_expressions(&statements, |e| first_n(&mut erased, e));
    assert!(direct_flow.is_break());
    assert_eq!(direct_flow, erased_flow);
    assert_eq!(direct, erased);
    assert_eq!(direct.len(), 25);

    let (mut direct, mut erased) = (Vec::new(), Vec::new());
    let _ = sqlparser::ast::visit_expressions(&statements, |e| {
        direct.push(e.to_string());
        ControlFlow::<()>::Continue(())
    });
    let _ = erased_visit_fn::visit_expressions(&statements, |e| {
        erased.push(e.to_string());
        ControlFlow::<()>::Continue(())
    });
    assert_eq!(direct, erased);
    assert!(direct.len() > 25);
}

#[test]
fn statement_and_mutable_closure_walkers_match_sqlparser() {
    let statements = statements();
    let (mut direct, mut erased) = (Vec::new(), Vec::new());
    let _ = sqlparser::ast::visit_statements(&statements, |s| {
        direct.push(s.to_string());
        ControlFlow::<()>::Continue(())
    });
    let _ = erased_visit_fn::visit_statements(&statements, |s| {
        erased.push(s.to_string());
        ControlFlow::<()>::Continue(())
    });
    assert_eq!(direct, erased);
    assert_eq!(direct.len(), statements.len());

    let (mut left, mut right) = (statements.clone(), statements);
    let rename = |expr: &mut Expr| {
        if let Expr::Identifier(ident) = expr {
            ident.value = ident.value.to_uppercase();
        }
        ControlFlow::<()>::Continue(())
    };
    let _ = sqlparser::ast::visit_expressions_mut(&mut left, rename);
    let _ = erased_visit_fn::visit_expressions_mut(&mut right, rename);
    assert_eq!(left, right);
}
