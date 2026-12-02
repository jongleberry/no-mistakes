use crate::erased_visit::VisitErased;
use crate::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{Expr, OrderBy, Query, Select, SelectItem, TableFactor, Update, Visitor};
use std::ops::ControlFlow;

mod names;
mod visibility;
use names::{wildcard, FromScope, QueryOrder};
use visibility::{ScopeRestriction, SourceScope};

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
        qualified: false,
        unqualified: Vec::new(),
        scopes: Vec::new(),
        order: Vec::new(),
        source_scopes: Vec::new(),
        join_conditions: Vec::new(),
    };
    if update.assignments.visit_erased(&mut reads).is_break() {
        return None;
    }
    reads.assignments = false;
    let items = update.returning.as_ref()?;
    reads.qualified = items
        .iter()
        .any(|item| matches!(item, SelectItem::Wildcard(_)) || wildcard::item(item, alias));
    if items.visit_erased(&mut reads).is_break() {
        return None;
    }
    (reads.qualified || !reads.unqualified.is_empty()).then_some(reads.unqualified)
}

struct Referenced<'a> {
    alias: &'a str,
    prior: &'a [String],
    exposed: &'a [String],
    assignments: bool,
    qualified: bool,
    unqualified: Vec<String>,
    scopes: Vec<FromScope>,
    order: Vec<QueryOrder>,
    source_scopes: Vec<SourceScope>,
    join_conditions: Vec<(*const Expr, ScopeRestriction)>,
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
        if self.assignments || self.scopes.iter().any(FromScope::unknown_columns) {
            return ControlFlow::Break(());
        }
        self.unqualified.push(name);
        ControlFlow::Continue(())
    }

    fn reads_qualified(&mut self) -> ControlFlow<()> {
        if self.assignments {
            return ControlFlow::Break(());
        }
        self.qualified = true;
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
            && self.reads_qualified().is_break()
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
        let Some(limit) = self
            .scopes
            .last()
            .and_then(|scope| scope.source_limit(factor))
        else {
            return ControlFlow::Continue(());
        };
        let non_lateral = matches!(factor, TableFactor::Derived { lateral: false, .. });
        let restriction = ScopeRestriction::enter(&mut self.scopes, non_lateral, 0..limit);
        let group = FromScope::named_group(factor);
        self.source_scopes.push(SourceScope {
            factor,
            restriction,
            join_group: group.is_some(),
        });
        if let Some(group) = group {
            self.scopes.push(group);
        }
        ControlFlow::Continue(())
    }

    fn post_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        if let Some(source) = self
            .source_scopes
            .pop_if(|scope| std::ptr::eq(scope.factor, factor))
        {
            if source.join_group {
                self.scopes.pop();
            }
            source.restriction.restore(&mut self.scopes);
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
        if let Some(limit) = self.scopes.last().and_then(|scope| scope.join_limit(expr)) {
            let restriction = ScopeRestriction::enter(&mut self.scopes, true, limit);
            self.join_conditions.push((expr, restriction));
        }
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
            return self.reads_qualified();
        }
        ControlFlow::Continue(())
    }

    fn post_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        if let Some((_, scope)) = self
            .join_conditions
            .pop_if(|(condition, _)| std::ptr::eq(*condition, expr))
        {
            scope.restore(&mut self.scopes);
        }
        ControlFlow::Continue(())
    }
}
