//! Closure walkers with the signatures of sqlparser's `visit_expressions`,
//! `visit_expressions_mut`, and `visit_statements`, routed through the shared
//! visitor types of [`crate::erased_visit`] so each closure type adds no AST walk.

use crate::erased_visit::{Flow, VisitErased};
use crate::erased_visit_mut::VisitMutErased;
use sqlparser::ast::{
    Expr, ObjectName, Statement, TableFactor, Visit, VisitMut, Visitor, VisitorMut,
};
use std::ops::ControlFlow;

struct ExprHook<'a>(&'a mut dyn FnMut(&Expr) -> Flow);

impl Visitor for ExprHook<'_> {
    type Break = ();
    fn pre_visit_expr(&mut self, expr: &Expr) -> Flow {
        (self.0)(expr)
    }
}

struct ExprHookMut<'a>(&'a mut dyn FnMut(&mut Expr) -> Flow);

impl VisitorMut for ExprHookMut<'_> {
    type Break = ();
    fn post_visit_expr(&mut self, expr: &mut Expr) -> Flow {
        (self.0)(expr)
    }
}

struct RelationHookMut<'a>(&'a mut dyn FnMut(&mut ObjectName) -> Flow);

impl VisitorMut for RelationHookMut<'_> {
    type Break = ();
    fn pre_visit_relation(&mut self, relation: &mut ObjectName) -> Flow {
        (self.0)(relation)
    }
}

struct StatementHook<'a>(&'a mut dyn FnMut(&Statement) -> Flow);

impl Visitor for StatementHook<'_> {
    type Break = ();
    fn pre_visit_statement(&mut self, statement: &Statement) -> Flow {
        (self.0)(statement)
    }
}

struct TableFactorHook<'a>(&'a mut dyn FnMut(&TableFactor) -> Flow);

impl Visitor for TableFactorHook<'_> {
    type Break = ();
    fn pre_visit_table_factor(&mut self, table_factor: &TableFactor) -> Flow {
        (self.0)(table_factor)
    }
}

fn capture<T, E>(
    mut visit: impl FnMut(&mut dyn FnMut(&T) -> Flow) -> Flow,
    mut f: impl FnMut(&T) -> ControlFlow<E>,
) -> ControlFlow<E> {
    let mut broke = None;
    let _ = visit(&mut |node| match f(node) {
        ControlFlow::Break(value) => {
            broke = Some(value);
            ControlFlow::Break(())
        }
        ControlFlow::Continue(()) => ControlFlow::Continue(()),
    });
    broke.map_or(ControlFlow::Continue(()), ControlFlow::Break)
}

pub fn visit_expressions<N: Visit + ?Sized, E>(
    node: &N,
    f: impl FnMut(&Expr) -> ControlFlow<E>,
) -> ControlFlow<E> {
    capture(|hook| node.visit_erased(&mut ExprHook(hook)), f)
}

pub fn visit_statements<N: Visit + ?Sized, E>(
    node: &N,
    f: impl FnMut(&Statement) -> ControlFlow<E>,
) -> ControlFlow<E> {
    capture(|hook| node.visit_erased(&mut StatementHook(hook)), f)
}

pub fn visit_table_factors<N: Visit + ?Sized, E>(
    node: &N,
    f: impl FnMut(&TableFactor) -> ControlFlow<E>,
) -> ControlFlow<E> {
    capture(|hook| node.visit_erased(&mut TableFactorHook(hook)), f)
}

pub fn visit_expressions_mut<N: VisitMut + ?Sized, E>(
    node: &mut N,
    mut f: impl FnMut(&mut Expr) -> ControlFlow<E>,
) -> ControlFlow<E> {
    let mut broke = None;
    let mut hook = |expr: &mut Expr| match f(expr) {
        ControlFlow::Break(value) => {
            broke = Some(value);
            ControlFlow::Break(())
        }
        ControlFlow::Continue(()) => ControlFlow::Continue(()),
    };
    let _ = node.visit_mut_erased(&mut ExprHookMut(&mut hook));
    broke.map_or(ControlFlow::Continue(()), ControlFlow::Break)
}

pub fn visit_relations_mut<N: VisitMut + ?Sized, E>(
    node: &mut N,
    mut f: impl FnMut(&mut ObjectName) -> ControlFlow<E>,
) -> ControlFlow<E> {
    let mut broke = None;
    let mut hook = |relation: &mut ObjectName| match f(relation) {
        ControlFlow::Break(value) => {
            broke = Some(value);
            ControlFlow::Break(())
        }
        ControlFlow::Continue(()) => ControlFlow::Continue(()),
    };
    let _ = node.visit_mut_erased(&mut RelationHookMut(&mut hook));
    broke.map_or(ControlFlow::Continue(()), ControlFlow::Break)
}
