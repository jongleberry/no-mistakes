use super::Scope;
use crate::erased_visit::VisitErased;
use crate::fx::FxHashSet;
use crate::idents::{dot_field_names, ident_key};
use crate::statements::keyed_lookups::{
    query::cte_scope::{CteResolver, CteScope, ScopedCtes},
    query::outputs::wildcard_owners::{
        factor_wildcards, function_wildcards, local_relation_key, projection_wildcards,
        WildcardOwners,
    },
    table::column_reference,
};
use sqlparser::ast::{Expr, Query, Select, TableFactor, Visitor};
use std::ops::ControlFlow;
mod bare;
mod dependencies;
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
    field_names: FxHashSet<*const Expr>,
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
            field_names: FxHashSet::default(),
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
        self.nested
            .enter_catalog_select(select, Some(&|name| ctes.contains(name)));
        self.windows.register_inactive(select, &[]);
        self.outputs.add_distinct_labels(select, Some(&cte_output));
        self.outputs
            .add_group_labels(select, &self.nested, Some(&cte_output));
        let isolate_wildcards = self.ctes.len() == self.outputs.projection_depth
            && self.outputs.wildcard_columns.is_some();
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
        self.nested
            .enter_catalog_factor(factor, Some(&|name| ctes.contains(name)));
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
        self.windows.enter(expr, &mut self.candidates);
        self.outputs.enter(expr, &mut self.candidates);
        self.nested.enter_expression(expr);
        match expr {
            Expr::Identifier(name)
                if !self.outputs.labels.contains(&std::ptr::from_ref(expr))
                    && !self.field_names.remove(&std::ptr::from_ref(expr)) =>
            {
                let name = ident_key(name);
                if !self.nested.contains_column(&name) {
                    self.bare(&name);
                }
            }
            Expr::CompoundIdentifier(parts) => {
                if let Some((name, qualifier)) = column_reference(parts) {
                    self.qualified(&qualifier, Some(&ident_key(name)));
                }
            }
            Expr::CompoundFieldAccess { access_chain, .. } => {
                self.field_names
                    .extend(dot_field_names(access_chain).map(std::ptr::from_ref));
            }
            Expr::QualifiedWildcard(name, _) => self.qualified(&local_relation_key(name), None),
            Expr::Function(function) => {
                self.read_named_window(function);
                let nested = self.ctes.len() > self.outputs.projection_depth.max(1);
                self.outputs
                    .include_row_function(function, &self.nested, nested);
                for name in function_wildcards(function) {
                    self.qualified(&local_relation_key(name), None);
                }
            }
            _ => {}
        }
        ControlFlow::Continue(())
    }

    fn post_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        self.nested.leave_expression(expr);
        self.outputs.leave(expr, &mut self.candidates);
        self.windows.leave(expr, &mut self.candidates);
        ControlFlow::Continue(())
    }
}
