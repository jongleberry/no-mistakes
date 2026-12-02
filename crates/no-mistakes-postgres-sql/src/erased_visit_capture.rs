//! `visit_erased` for visitors whose `Break` is not `()`.

use crate::erased_visit::{Flow, VisitErased};
use sqlparser::ast::{
    Expr, GroupByExpr, Ident, ObjectName, OrderBy, OrderByExpr, Query, Select, Statement,
    TableFactor, ValueWithSpan, Visit, Visitor,
};
use std::ops::ControlFlow;

pub trait VisitCaptured {
    fn visit_captured<V: Visitor>(&self, visitor: &mut V) -> ControlFlow<V::Break>;
}

impl<N: Visit + ?Sized> VisitCaptured for N {
    fn visit_captured<V: Visitor>(&self, visitor: &mut V) -> ControlFlow<V::Break> {
        let mut capture = Capture {
            visitor,
            broke: None,
        };
        let _ = self.visit_erased(&mut capture);
        capture
            .broke
            .map_or(ControlFlow::Continue(()), ControlFlow::Break)
    }
}

struct Capture<'a, V: Visitor> {
    visitor: &'a mut V,
    broke: Option<V::Break>,
}

impl<V: Visitor> Capture<'_, V> {
    fn step(&mut self, call: impl FnOnce(&mut V) -> ControlFlow<V::Break>) -> Flow {
        match call(self.visitor) {
            ControlFlow::Break(value) => {
                self.broke = Some(value);
                ControlFlow::Break(())
            }
            ControlFlow::Continue(()) => ControlFlow::Continue(()),
        }
    }
}

#[deny(clippy::missing_trait_methods)]
impl<V: Visitor> Visitor for Capture<'_, V> {
    type Break = ();

    fn pre_visit_query(&mut self, node: &Query) -> Flow {
        self.step(|visitor| visitor.pre_visit_query(node))
    }
    fn post_visit_query(&mut self, node: &Query) -> Flow {
        self.step(|visitor| visitor.post_visit_query(node))
    }
    fn pre_visit_select(&mut self, node: &Select) -> Flow {
        self.step(|visitor| visitor.pre_visit_select(node))
    }
    fn post_visit_select(&mut self, node: &Select) -> Flow {
        self.step(|visitor| visitor.post_visit_select(node))
    }
    fn pre_visit_relation(&mut self, node: &ObjectName) -> Flow {
        self.step(|visitor| visitor.pre_visit_relation(node))
    }
    fn post_visit_relation(&mut self, node: &ObjectName) -> Flow {
        self.step(|visitor| visitor.post_visit_relation(node))
    }
    fn pre_visit_table_factor(&mut self, node: &TableFactor) -> Flow {
        self.step(|visitor| visitor.pre_visit_table_factor(node))
    }
    fn post_visit_table_factor(&mut self, node: &TableFactor) -> Flow {
        self.step(|visitor| visitor.post_visit_table_factor(node))
    }
    fn pre_visit_expr(&mut self, node: &Expr) -> Flow {
        self.step(|visitor| visitor.pre_visit_expr(node))
    }
    fn post_visit_expr(&mut self, node: &Expr) -> Flow {
        self.step(|visitor| visitor.post_visit_expr(node))
    }
    fn pre_visit_statement(&mut self, node: &Statement) -> Flow {
        self.step(|visitor| visitor.pre_visit_statement(node))
    }
    fn post_visit_statement(&mut self, node: &Statement) -> Flow {
        self.step(|visitor| visitor.post_visit_statement(node))
    }
    fn pre_visit_value(&mut self, node: &ValueWithSpan) -> Flow {
        self.step(|visitor| visitor.pre_visit_value(node))
    }
    fn post_visit_value(&mut self, node: &ValueWithSpan) -> Flow {
        self.step(|visitor| visitor.post_visit_value(node))
    }
    fn pre_visit_ident(&mut self, node: &Ident) -> Flow {
        self.step(|visitor| visitor.pre_visit_ident(node))
    }
    fn post_visit_ident(&mut self, node: &Ident) -> Flow {
        self.step(|visitor| visitor.post_visit_ident(node))
    }
    fn pre_visit_order_by(&mut self, node: &OrderBy) -> Flow {
        self.step(|visitor| visitor.pre_visit_order_by(node))
    }
    fn post_visit_order_by(&mut self, node: &OrderBy) -> Flow {
        self.step(|visitor| visitor.post_visit_order_by(node))
    }
    fn pre_visit_order_by_expr(&mut self, node: &OrderByExpr) -> Flow {
        self.step(|visitor| visitor.pre_visit_order_by_expr(node))
    }
    fn post_visit_order_by_expr(&mut self, node: &OrderByExpr) -> Flow {
        self.step(|visitor| visitor.post_visit_order_by_expr(node))
    }
    fn pre_visit_group_by(&mut self, node: &GroupByExpr) -> Flow {
        self.step(|visitor| visitor.pre_visit_group_by(node))
    }
    fn post_visit_group_by(&mut self, node: &GroupByExpr) -> Flow {
        self.step(|visitor| visitor.post_visit_group_by(node))
    }
}
