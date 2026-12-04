use super::Scope;
use crate::erased_visit::VisitErased;
use crate::fx::FxHashSet;
use crate::idents::table_factor_named_argument_labels;
use crate::output_label::EnclosingColumnName;
use crate::statements::keyed_lookups::{
    query::cte_scope::{CteResolver, CteScope, ScopedCtes},
    query::outputs::wildcard_owners::{
        factor_wildcards, local_relation_key, projection_wildcards, WildcardOwners,
    },
};
use sqlparser::ast::{Expr, Query, Select, TableFactor, Visitor};
use std::ops::ControlFlow;
mod bare;
mod dependencies;
mod expressions;
mod outputs;
mod qualified;
mod windows;
pub(super) use bare::{possible_columns, preceding_column};
pub(super) use dependencies::LateralDependencies;
pub(in super::super) use dependencies::{RowDependencies, RowDependency};

pub(super) fn dependencies(
    factor: &TableFactor,
    prefix: &Scope,
    ancestors: &[Scope],
    outer: &[Scope],
    outer_ctes: &dyn CteResolver,
) -> LateralDependencies {
    let mut references = References::new(prefix, ancestors, outer, outer_ctes);
    let column = |name: &str| prefix.visible_single_column(ancestors, outer, name);
    references.outputs = outputs::OutputUses::for_factor(factor, outer_ctes, &column);
    references.windows = windows::NamedWindows::for_factor(factor);
    let _ = factor.visit_erased(&mut references);
    references.outputs.finish(references.candidates)
}

pub(super) fn match_dependencies(
    predicate: &Expr,
    scope: &Scope,
    ancestors: &[Scope],
    outer: &[Scope],
    outer_ctes: &dyn CteResolver,
) -> RowDependencies {
    let mut references = References::new(scope, ancestors, outer, outer_ctes);
    let _ = predicate.visit_erased(&mut references);
    references.candidates
}

struct References<'a> {
    prefix: &'a Scope,
    ancestors: &'a [Scope],
    outer: &'a [Scope],
    outer_ctes: &'a dyn CteResolver,
    ctes: Vec<CteScope>,
    nested: WildcardOwners,
    candidates: RowDependencies,
    outputs: outputs::OutputUses,
    ignored_names: FxHashSet<*const Expr>,
    windows: windows::NamedWindows<'a>,
}

impl<'a> References<'a> {
    fn new(
        prefix: &'a Scope,
        ancestors: &'a [Scope],
        outer: &'a [Scope],
        outer_ctes: &'a dyn CteResolver,
    ) -> Self {
        Self {
            prefix,
            ancestors,
            outer,
            outer_ctes,
            ctes: Vec::new(),
            nested: WildcardOwners::default(),
            candidates: RowDependencies::default(),
            outputs: outputs::OutputUses::default(),
            ignored_names: FxHashSet::default(),
            windows: windows::NamedWindows::default(),
        }
    }
}

impl Visitor for References<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        self.nested.enter_query(query);
        self.windows.enter_query(query);
        let ctes = ScopedCtes::new(&self.ctes, self.outer_ctes);
        let outer_single = |name: &str| ctes.single_output(name);
        let columns = |name: &str| {
            self.prefix
                .visible_single_column(self.ancestors, self.outer, name)
        };
        self.outputs
            .add_order_labels(query, Some(&outer_single), &columns);
        self.ctes
            .push(CteScope::new_with_outer(query, Some(&outer_single)));
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        self.nested.leave_query();
        self.ctes.pop();
        if let Some(parent) = self.ctes.last_mut() {
            parent.finish_child(std::ptr::from_ref(query));
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        let ctes = ScopedCtes::new(&self.ctes, self.outer_ctes);
        let cte_output = |name: &str| ctes.single_output(name);
        self.nested.enter_catalog_select(select, Some(&ctes));
        self.windows.register_inactive(select, &[]);
        let columns = |name: &str| {
            self.prefix
                .visible_single_column(self.ancestors, self.outer, name)
        };
        let enclosing = self
            .outputs
            .is_root_select(select)
            .then_some(&columns as EnclosingColumnName<'_>);
        self.outputs
            .add_distinct_labels(select, Some(&cte_output), enclosing);
        self.outputs
            .add_group_labels(select, &self.nested, Some(&cte_output), enclosing);
        let isolate_wildcards =
            self.outputs.is_root_select(select) && self.outputs.wildcard_columns.is_some();
        let previous = isolate_wildcards.then(|| std::mem::take(&mut self.candidates));
        for name in projection_wildcards(&select.projection) {
            self.qualified(&local_relation_key(name), None);
        }
        if let (Some(previous), Some(wildcards)) = (previous, &mut self.outputs.wildcard_columns) {
            wildcards.extend(std::mem::replace(&mut self.candidates, previous));
        }
        ControlFlow::Continue(())
    }

    fn post_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        self.nested.leave_select(select);
        ControlFlow::Continue(())
    }

    fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        let ctes = ScopedCtes::new(&self.ctes, self.outer_ctes);
        self.nested.enter_catalog_factor(factor, Some(&ctes));
        self.ignored_names
            .extend(table_factor_named_argument_labels(factor).map(std::ptr::from_ref));
        for name in factor_wildcards(factor) {
            self.qualified(&local_relation_key(name), None);
        }
        ControlFlow::Continue(())
    }

    fn post_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        self.nested.leave_factor(factor);
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        self.enter_expr(expr);
        ControlFlow::Continue(())
    }

    fn post_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        self.leave_expr(expr);
        ControlFlow::Continue(())
    }
}
