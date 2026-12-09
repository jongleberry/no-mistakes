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
#[expect(
    clippy::disallowed_methods,
    reason = "Compare the shared walk with sqlparser directly"
)]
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
#[expect(
    clippy::disallowed_methods,
    reason = "Compare the shared walk with sqlparser directly"
)]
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

#[cfg(clippy)]
#[test]
#[expect(clippy::disallowed_methods, reason = "Guard direct closure walkers")]
fn direct_expression_walker_is_disallowed() {
    mod reexport {
        pub use sqlparser::ast::visit_expressions;
    }
    use reexport::visit_expressions as walker;
    let _ = walker(&statements(), |_: &Expr| ControlFlow::<()>::Continue(()));
}

#[cfg(clippy)]
#[test]
#[expect(clippy::disallowed_methods, reason = "Guard direct closure walkers")]
fn direct_mutable_expression_walker_is_disallowed() {
    use sqlparser::ast::*;
    let _ = visit_expressions_mut(&mut statements(), |_| ControlFlow::<()>::Continue(()));
}

#[cfg(clippy)]
#[test]
#[expect(clippy::disallowed_methods, reason = "Guard direct closure walkers")]
fn direct_relation_walker_is_disallowed() {
    let _ = sqlparser::ast::visit_relations(&statements(), |_| ControlFlow::<()>::Continue(()));
}

#[cfg(clippy)]
#[test]
#[expect(clippy::disallowed_methods, reason = "Guard direct closure walkers")]
fn direct_mutable_relation_walker_is_disallowed() {
    let _ =
        sqlparser::ast::visit_relations_mut(&mut statements(), |_| ControlFlow::<()>::Continue(()));
}

#[cfg(clippy)]
#[test]
#[expect(clippy::disallowed_methods, reason = "Guard direct closure walkers")]
fn direct_statement_walker_is_disallowed() {
    let _ = sqlparser::ast::visit_statements(&statements(), |_| ControlFlow::<()>::Continue(()));
}

#[cfg(clippy)]
#[test]
#[expect(clippy::disallowed_methods, reason = "Guard direct closure walkers")]
fn direct_mutable_statement_walker_is_disallowed() {
    let _ =
        sqlparser::ast::visit_statements_mut(
            &mut statements(),
            |_| ControlFlow::<()>::Continue(()),
        );
}

#[cfg(clippy)]
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Guard direct walker function values"
)]
fn direct_walker_function_value_is_disallowed() {
    let walker = sqlparser::ast::visit_expressions;
    let _ = walker(&statements(), |_: &Expr| ControlFlow::<()>::Continue(()));
}

#[test]
fn mutable_relation_walker_propagates_break_values() {
    let mut statements = statements();
    let flow =
        erased_visit_fn::visit_relations_mut(&mut statements, |_| ControlFlow::Break("stop"));
    assert_eq!(flow, ControlFlow::Break("stop"));
}

#[test]
fn unrelated_visit_is_allowed() {
    struct Other;
    impl Other {
        fn visit(&self, visitor: &mut usize) {
            *visitor += 1;
        }
    }
    let mut visitor = 0;
    Other.visit(&mut visitor);
    assert_eq!(visitor, 1);
}
