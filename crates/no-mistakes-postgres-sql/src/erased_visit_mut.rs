//! Mutable counterpart of [`crate::erased_visit`]: one shared `VisitorMut` type.

use crate::erased_visit::Flow;
use sqlparser::ast::{
    Expr, GroupByExpr, Ident, ObjectName, OrderBy, OrderByExpr, Query, Select, Statement,
    TableFactor, ValueWithSpan, VisitMut, VisitorMut,
};

pub trait VisitMutErased {
    fn visit_mut_erased<V: VisitorMut<Break = ()>>(&mut self, visitor: &mut V) -> Flow;
}

impl<N: VisitMut + ?Sized> VisitMutErased for N {
    fn visit_mut_erased<V: VisitorMut<Break = ()>>(&mut self, visitor: &mut V) -> Flow {
        walk_mut_dyn(self, visitor)
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "The shared walker owns the sqlparser traversal"
)]
fn walk_mut_dyn<N: VisitMut + ?Sized>(
    node: &mut N,
    visitor: &mut dyn VisitorMut<Break = ()>,
) -> Flow {
    node.visit(&mut ErasedMut(visitor))
}

struct ErasedMut<'a>(&'a mut dyn VisitorMut<Break = ()>);

#[deny(clippy::missing_trait_methods)]
impl VisitorMut for ErasedMut<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, node: &mut Query) -> Flow {
        self.0.pre_visit_query(node)
    }
    fn post_visit_query(&mut self, node: &mut Query) -> Flow {
        self.0.post_visit_query(node)
    }
    fn pre_visit_select(&mut self, node: &mut Select) -> Flow {
        self.0.pre_visit_select(node)
    }
    fn post_visit_select(&mut self, node: &mut Select) -> Flow {
        self.0.post_visit_select(node)
    }
    fn pre_visit_relation(&mut self, node: &mut ObjectName) -> Flow {
        self.0.pre_visit_relation(node)
    }
    fn post_visit_relation(&mut self, node: &mut ObjectName) -> Flow {
        self.0.post_visit_relation(node)
    }
    fn pre_visit_table_factor(&mut self, node: &mut TableFactor) -> Flow {
        self.0.pre_visit_table_factor(node)
    }
    fn post_visit_table_factor(&mut self, node: &mut TableFactor) -> Flow {
        self.0.post_visit_table_factor(node)
    }
    fn pre_visit_expr(&mut self, node: &mut Expr) -> Flow {
        self.0.pre_visit_expr(node)
    }
    fn post_visit_expr(&mut self, node: &mut Expr) -> Flow {
        self.0.post_visit_expr(node)
    }
    fn pre_visit_statement(&mut self, node: &mut Statement) -> Flow {
        self.0.pre_visit_statement(node)
    }
    fn post_visit_statement(&mut self, node: &mut Statement) -> Flow {
        self.0.post_visit_statement(node)
    }
    fn pre_visit_value(&mut self, node: &mut ValueWithSpan) -> Flow {
        self.0.pre_visit_value(node)
    }
    fn post_visit_value(&mut self, node: &mut ValueWithSpan) -> Flow {
        self.0.post_visit_value(node)
    }
    fn pre_visit_ident(&mut self, node: &mut Ident) -> Flow {
        self.0.pre_visit_ident(node)
    }
    fn post_visit_ident(&mut self, node: &mut Ident) -> Flow {
        self.0.post_visit_ident(node)
    }
    fn pre_visit_order_by(&mut self, node: &mut OrderBy) -> Flow {
        self.0.pre_visit_order_by(node)
    }
    fn post_visit_order_by(&mut self, node: &mut OrderBy) -> Flow {
        self.0.post_visit_order_by(node)
    }
    fn pre_visit_order_by_expr(&mut self, node: &mut OrderByExpr) -> Flow {
        self.0.pre_visit_order_by_expr(node)
    }
    fn post_visit_order_by_expr(&mut self, node: &mut OrderByExpr) -> Flow {
        self.0.post_visit_order_by_expr(node)
    }
    fn pre_visit_group_by(&mut self, node: &mut GroupByExpr) -> Flow {
        self.0.pre_visit_group_by(node)
    }
    fn post_visit_group_by(&mut self, node: &mut GroupByExpr) -> Flow {
        self.0.post_visit_group_by(node)
    }
}
