use super::Scope;
use crate::erased_visit::VisitErased;
use crate::fx::FxHashSet;
use crate::idents::{dot_field_names, ident_key};
use crate::statements::keyed_lookups::query::outputs::wildcard_owners::{
    factor_wildcards, function_wildcards, local_relation_key, WildcardOwners,
};
use crate::statements::keyed_lookups::{query::cte_scope::CteScope, table::column_reference};
use sqlparser::ast::{
    Expr, Query, Select, SelectItem, SelectItemQualifiedWildcardKind, TableFactor, Visitor,
};
use std::ops::ControlFlow;
mod bare;
mod dependencies;
mod outputs;
mod qualified;
mod windows;
pub(super) use bare::{possible_columns, preceding_column};
pub(super) use dependencies::LateralDependencies;
pub(in super::super) use dependencies::{RowDependencies, RowDependency};
use outputs::OutputUses;
pub(super) fn dependencies(
    factor: &TableFactor,
    prefix: &Scope,
    ancestors: &[Scope],
    outer: &[Scope],
    outer_cte: &dyn Fn(&str) -> bool,
) -> LateralDependencies {
    let mut references = References::new(prefix, ancestors, outer, outer_cte);
    references.outputs = OutputUses::for_factor(factor);
    references.windows = windows::NamedWindows::for_factor(factor);
    if let TableFactor::Derived { subquery, .. } = factor {
        references.root_query = Some(std::ptr::from_ref(subquery.as_ref()));
    }
    let _ = factor.visit_erased(&mut references);
    references.outputs.finish(references.candidates)
}

pub(super) fn match_dependencies(
    predicate: &Expr,
    scope: &Scope,
    ancestors: &[Scope],
    outer: &[Scope],
    outer_cte: &dyn Fn(&str) -> bool,
) -> RowDependencies {
    let mut references = References::new(scope, ancestors, outer, outer_cte);
    let _ = predicate.visit_erased(&mut references);
    references.candidates
}

struct References<'a> {
    prefix: &'a Scope,
    ancestors: &'a [Scope],
    outer: &'a [Scope],
    outer_cte: &'a dyn Fn(&str) -> bool,
    ctes: Vec<CteScope>,
    nested: WildcardOwners,
    candidates: RowDependencies,
    outputs: OutputUses,
    field_names: FxHashSet<*const Expr>,
    root_query: Option<*const Query>,
    windows: windows::NamedWindows<'a>,
}

impl<'a> References<'a> {
    fn new(
        prefix: &'a Scope,
        ancestors: &'a [Scope],
        outer: &'a [Scope],
        outer_cte: &'a dyn Fn(&str) -> bool,
    ) -> Self {
        Self {
            prefix,
            ancestors,
            outer,
            outer_cte,
            ctes: Vec::new(),
            nested: WildcardOwners::default(),
            candidates: RowDependencies::default(),
            outputs: OutputUses::default(),
            field_names: FxHashSet::default(),
            root_query: None,
            windows: windows::NamedWindows::default(),
        }
    }
}

impl Visitor for References<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        self.nested.enter_query(query);
        self.windows.enter_query(query);
        self.ctes.push(CteScope::new(query));
        self.outputs
            .add_order_labels(query, self.root_query == Some(std::ptr::from_ref(query)));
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
        let ctes = &self.ctes;
        let outer_cte = self.outer_cte;
        let is_cte = |name: &str| ctes.iter().any(|cte| cte.contains(name)) || outer_cte(name);
        self.nested.enter_catalog_select(select, Some(&is_cte));
        self.windows.register_inactive(select, &[]);
        self.outputs.add_distinct_labels(select);
        self.outputs.add_group_labels(select, &self.nested);
        let isolate_wildcards = self.ctes.len() == self.outputs.projection_depth
            && self.outputs.wildcard_columns.is_some();
        let previous = isolate_wildcards.then(|| std::mem::take(&mut self.candidates));
        for item in &select.projection {
            if let SelectItem::QualifiedWildcard(
                SelectItemQualifiedWildcardKind::ObjectName(name),
                _,
            ) = item
            {
                self.qualified(&local_relation_key(name), None);
            }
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
        let ctes = &self.ctes;
        let outer_cte = self.outer_cte;
        let is_cte = |name: &str| ctes.iter().any(|cte| cte.contains(name)) || outer_cte(name);
        self.nested.enter_catalog_factor(factor, Some(&is_cte));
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
