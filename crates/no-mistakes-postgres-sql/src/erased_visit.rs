//! Walks a sqlparser AST with one shared visitor type.
//!
//! `Visit::visit` is generated per visitor type for every AST node, so each
//! distinct `Visitor` impl multiplies the release compile time of this crate.
//! `visit_erased` routes every visitor through [`Erased`], which instantiates the AST
//! walk once. See docs/development/compile-time.md.

use sqlparser::ast::{
    Expr, GroupByExpr, Ident, ObjectName, OrderBy, OrderByExpr, Query, Select, Statement,
    TableFactor, ValueWithSpan, Visit, Visitor,
};
use std::ops::ControlFlow;

pub type Flow = ControlFlow<()>;

pub trait VisitErased {
    fn visit_erased<V: Visitor<Break = ()>>(&self, visitor: &mut V) -> Flow;
}

impl<N: Visit + ?Sized> VisitErased for N {
    fn visit_erased<V: Visitor<Break = ()>>(&self, visitor: &mut V) -> Flow {
        walk_dyn(self, visitor)
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "The shared walker owns the sqlparser traversal"
)]
fn walk_dyn<N: Visit + ?Sized>(node: &N, visitor: &mut dyn Visitor<Break = ()>) -> Flow {
    node.visit(&mut Erased(visitor))
}

struct Erased<'a>(&'a mut dyn Visitor<Break = ()>);

#[deny(clippy::missing_trait_methods)]
impl Visitor for Erased<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, node: &Query) -> Flow {
        self.0.pre_visit_query(node)
    }
    fn post_visit_query(&mut self, node: &Query) -> Flow {
        self.0.post_visit_query(node)
    }
    fn pre_visit_select(&mut self, node: &Select) -> Flow {
        self.0.pre_visit_select(node)
    }
    fn post_visit_select(&mut self, node: &Select) -> Flow {
        self.0.post_visit_select(node)
    }
    fn pre_visit_relation(&mut self, node: &ObjectName) -> Flow {
        self.0.pre_visit_relation(node)
    }
    fn post_visit_relation(&mut self, node: &ObjectName) -> Flow {
        self.0.post_visit_relation(node)
    }
    fn pre_visit_table_factor(&mut self, node: &TableFactor) -> Flow {
        self.0.pre_visit_table_factor(node)
    }
    fn post_visit_table_factor(&mut self, node: &TableFactor) -> Flow {
        self.0.post_visit_table_factor(node)
    }
    fn pre_visit_expr(&mut self, node: &Expr) -> Flow {
        self.0.pre_visit_expr(node)
    }
    fn post_visit_expr(&mut self, node: &Expr) -> Flow {
        self.0.post_visit_expr(node)
    }
    fn pre_visit_statement(&mut self, node: &Statement) -> Flow {
        self.0.pre_visit_statement(node)
    }
    fn post_visit_statement(&mut self, node: &Statement) -> Flow {
        self.0.post_visit_statement(node)
    }
    fn pre_visit_value(&mut self, node: &ValueWithSpan) -> Flow {
        self.0.pre_visit_value(node)
    }
    fn post_visit_value(&mut self, node: &ValueWithSpan) -> Flow {
        self.0.post_visit_value(node)
    }
    fn pre_visit_ident(&mut self, node: &Ident) -> Flow {
        self.0.pre_visit_ident(node)
    }
    fn post_visit_ident(&mut self, node: &Ident) -> Flow {
        self.0.post_visit_ident(node)
    }
    fn pre_visit_order_by(&mut self, node: &OrderBy) -> Flow {
        self.0.pre_visit_order_by(node)
    }
    fn post_visit_order_by(&mut self, node: &OrderBy) -> Flow {
        self.0.post_visit_order_by(node)
    }
    fn pre_visit_order_by_expr(&mut self, node: &OrderByExpr) -> Flow {
        self.0.pre_visit_order_by_expr(node)
    }
    fn post_visit_order_by_expr(&mut self, node: &OrderByExpr) -> Flow {
        self.0.post_visit_order_by_expr(node)
    }
    fn pre_visit_group_by(&mut self, node: &GroupByExpr) -> Flow {
        self.0.pre_visit_group_by(node)
    }
    fn post_visit_group_by(&mut self, node: &GroupByExpr) -> Flow {
        self.0.post_visit_group_by(node)
    }
}
