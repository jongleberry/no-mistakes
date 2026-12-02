//! The erased walks must call every hook of a visitor in sqlparser's order.

use crate::erased_visit::VisitErased;
use crate::erased_visit_capture::VisitCaptured;
use crate::erased_visit_fn;
use crate::erased_visit_mut::VisitMutErased;
use sqlparser::ast::{
    Expr, GroupByExpr, Ident, ObjectName, OrderBy, OrderByExpr, Query, Select, Statement,
    TableFactor, ValueWithSpan, Visit, VisitMut, Visitor, VisitorMut,
};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;
use std::collections::BTreeSet;
use std::fmt::Display;
use std::ops::ControlFlow;

const SQL: &str = include_str!("../../../fixtures/postgres/erased-visit/walk.sql");

fn statements() -> Vec<Statement> {
    Parser::parse_sql(&PostgreSqlDialect {}, SQL).expect("fixture parses")
}

#[derive(Default)]
struct Recorder {
    log: Vec<String>,
    stop_at: Option<usize>,
}

impl Recorder {
    fn stopping_at(stop_at: usize) -> Self {
        Self {
            log: Vec::new(),
            stop_at: Some(stop_at),
        }
    }

    fn record(&mut self, hook: &str, node: &impl Display) -> ControlFlow<String> {
        self.log.push(format!("{hook} {node}"));
        if self.stop_at == Some(self.log.len()) {
            ControlFlow::Break(format!("stopped at {hook}"))
        } else {
            ControlFlow::Continue(())
        }
    }
}

macro_rules! hooks {
    ($convert:expr, $($hook:ident($node:ty);)*) => {$(
        fn $hook(&mut self, node: &$node) -> ControlFlow<Self::Break> {
            self.0.record(stringify!($hook), node).map_break($convert)
        }
    )*};
}

macro_rules! hooks_mut {
    ($convert:expr, $($hook:ident($node:ty);)*) => {$(
        fn $hook(&mut self, node: &mut $node) -> ControlFlow<Self::Break> {
            self.0.record(stringify!($hook), &*node).map_break($convert)
        }
    )*};
}

macro_rules! hook_list {
    ($macro:ident, $convert:expr) => {
        $macro! {
            $convert,
            pre_visit_query(Query); post_visit_query(Query);
            pre_visit_select(Select); post_visit_select(Select);
            pre_visit_relation(ObjectName); post_visit_relation(ObjectName);
            pre_visit_table_factor(TableFactor); post_visit_table_factor(TableFactor);
            pre_visit_expr(Expr); post_visit_expr(Expr);
            pre_visit_statement(Statement); post_visit_statement(Statement);
            pre_visit_value(ValueWithSpan); post_visit_value(ValueWithSpan);
            pre_visit_ident(Ident); post_visit_ident(Ident);
            pre_visit_order_by(OrderBy); post_visit_order_by(OrderBy);
            pre_visit_order_by_expr(OrderByExpr); post_visit_order_by_expr(OrderByExpr);
            pre_visit_group_by(GroupByExpr); post_visit_group_by(GroupByExpr);
        }
    };
}

struct Unit(Recorder);

impl Visitor for Unit {
    type Break = ();
    hook_list!(hooks, |_| ());
}

struct Tagged(Recorder);

impl Visitor for Tagged {
    type Break = String;
    hook_list!(hooks, |reason| reason);
}

struct UnitMut(Recorder);

impl VisitorMut for UnitMut {
    type Break = ();
    hook_list!(hooks_mut, |_| ());
}

#[test]
fn every_hook_fires_in_sqlparser_order() {
    let statements = statements();
    let mut direct = Unit(Recorder::default());
    let mut erased = Unit(Recorder::default());
    let _ = Visit::visit(&statements, &mut direct);
    let _ = statements.visit_erased(&mut erased);
    assert_eq!(direct.0.log, erased.0.log);
    let hooks: BTreeSet<_> = erased
        .0
        .log
        .iter()
        .filter_map(|line| line.split(' ').next())
        .collect();
    assert_eq!(hooks.len(), 22, "fixture must reach every hook: {hooks:?}");
}

#[test]
fn an_early_break_stops_both_walks_at_the_same_hook() {
    let statements = statements();
    for stop in [1, 2, 17, 101, 400] {
        let mut direct = Unit(Recorder::stopping_at(stop));
        let mut erased = Unit(Recorder::stopping_at(stop));
        assert_eq!(
            Visit::visit(&statements, &mut direct),
            statements.visit_erased(&mut erased)
        );
        assert_eq!(direct.0.log, erased.0.log);
        assert_eq!(erased.0.log.len(), stop);
    }
}

#[test]
fn captured_breaks_carry_the_visitors_value() {
    let statements = statements();
    for stop in [1, 17, 101, 10_000] {
        let mut direct = Tagged(Recorder::stopping_at(stop));
        let mut captured = Tagged(Recorder::stopping_at(stop));
        assert_eq!(
            Visit::visit(&statements, &mut direct),
            statements.visit_captured(&mut captured)
        );
        assert_eq!(direct.0.log, captured.0.log);
    }
}

struct Rename;

impl VisitorMut for Rename {
    type Break = ();
    fn post_visit_ident(&mut self, ident: &mut Ident) -> ControlFlow<()> {
        ident.value = ident.value.to_uppercase();
        ControlFlow::Continue(())
    }
}

#[test]
fn mutable_walks_match_and_apply_edits() {
    let mut direct = statements();
    let mut erased = statements();
    let (mut a, mut b) = (UnitMut(Recorder::default()), UnitMut(Recorder::default()));
    let _ = VisitMut::visit(&mut direct, &mut a);
    let _ = erased.visit_mut_erased(&mut b);
    assert_eq!(a.0.log, b.0.log);
    let (mut a, mut b) = (
        UnitMut(Recorder::stopping_at(40)),
        UnitMut(Recorder::stopping_at(40)),
    );
    assert_eq!(
        VisitMut::visit(&mut direct, &mut a),
        erased.visit_mut_erased(&mut b)
    );
    assert_eq!(a.0.log, b.0.log);

    let _ = VisitMut::visit(&mut direct, &mut Rename);
    let _ = erased.visit_mut_erased(&mut Rename);
    assert_eq!(direct, erased);
    assert_ne!(direct, statements());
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
