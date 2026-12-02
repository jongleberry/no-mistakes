use crate::erased_visit::VisitErased;
use crate::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{Expr, OrderBy, Query, Select, TableFactor, Update, Visitor};
use std::ops::ControlFlow;

mod names;
use names::{wildcard, FromScope, QueryOrder};

pub(super) fn prior_reads(
    update: &Update,
    alias: &str,
    prior: &[String],
    exposed: &[String],
) -> Option<Vec<String>> {
    let mut reads = Referenced {
        alias,
        prior,
        exposed,
        assignments: true,
        unqualified: Vec::new(),
        scopes: Vec::new(),
        order: Vec::new(),
        source_scopes: Vec::new(),
    };
    if update.assignments.visit_erased(&mut reads).is_break() {
        return None;
    }
    reads.assignments = false;
    let items = update.returning.as_ref()?;
    if items.iter().any(|item| wildcard::item(item, alias))
        || items.visit_erased(&mut reads).is_break()
    {
        return Some(Vec::new());
    }
    (!reads.unqualified.is_empty()).then_some(reads.unqualified)
}

struct Referenced<'a> {
    alias: &'a str,
    prior: &'a [String],
    exposed: &'a [String],
    assignments: bool,
    unqualified: Vec<String>,
    scopes: Vec<FromScope>,
    order: Vec<QueryOrder>,
    source_scopes: Vec<(*const TableFactor, usize, usize)>,
}

impl Referenced<'_> {
    fn alias_shadowed(&self) -> bool {
        self.scopes.iter().any(|scope| scope.has_alias(self.alias))
    }

    fn reads_bare(&mut self, name: String) -> ControlFlow<()> {
        let column = self.prior.contains(&name);
        let row = name == self.alias && !self.exposed.contains(&name) && !self.alias_shadowed();
        if !(column || row) || self.scopes.iter().any(|scope| scope.has_column(&name)) {
            return ControlFlow::Continue(());
        }
        if self.assignments {
            return ControlFlow::Break(());
        }
        if !self.scopes.iter().any(FromScope::unknown_columns) {
            self.unqualified.push(name);
        }
        ControlFlow::Continue(())
    }
}

impl Visitor for Referenced<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        self.order.push(QueryOrder::new(query));
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.order.pop();
        ControlFlow::Continue(())
    }

    fn pre_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        let scope = FromScope::new(select);
        if !self.alias_shadowed()
            && !scope.has_alias(self.alias)
            && select
                .projection
                .iter()
                .any(|item| wildcard::item(item, self.alias))
        {
            return ControlFlow::Break(());
        }
        self.scopes.push(scope);
        ControlFlow::Continue(())
    }

    fn post_visit_select(&mut self, _: &Select) -> ControlFlow<()> {
        self.scopes.pop();
        ControlFlow::Continue(())
    }

    fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        if let Some(scope) = self.scopes.last_mut() {
            if let Some(limit) = scope.source_limit(factor) {
                let previous = std::mem::replace(&mut scope.visible, limit);
                self.source_scopes
                    .push((factor, self.scopes.len() - 1, previous));
            }
        }
        ControlFlow::Continue(())
    }

    fn post_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        if self
            .source_scopes
            .last()
            .is_some_and(|(source, ..)| std::ptr::eq(*source, factor))
        {
            let (_, index, previous) = self.source_scopes.pop().expect("matching source scope");
            self.scopes[index].visible = previous;
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_order_by(&mut self, order: &OrderBy) -> ControlFlow<()> {
        if let Some(tail) = self.order.last_mut().filter(|tail| tail.is_order(order)) {
            self.scopes.push(std::mem::take(&mut tail.scope));
        }
        ControlFlow::Continue(())
    }

    fn post_visit_order_by(&mut self, order: &OrderBy) -> ControlFlow<()> {
        if self.order.last().is_some_and(|tail| tail.is_order(order)) {
            self.scopes.pop();
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        if self.order.iter().any(|order| order.is_output_ref(expr)) {
            return ControlFlow::Continue(());
        }
        if let Expr::Identifier(name) = unwrap_expr(expr) {
            return self.reads_bare(ident_key(name));
        }
        if !self.alias_shadowed()
            && (super::qualified_column(expr, self.alias)
                .is_some_and(|column| self.prior.contains(&column))
                || wildcard::expression(expr, self.alias))
        {
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    }
}
