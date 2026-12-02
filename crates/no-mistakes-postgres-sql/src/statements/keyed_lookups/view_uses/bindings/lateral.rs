use super::Scope;
use crate::erased_visit::VisitErased;
use crate::idents::{ident_key, relation_part_key};
use crate::statements::keyed_lookups::query::outputs::wildcard_owners::{
    factor_wildcards, function_wildcards, local_relation_key, WildcardOwners,
};
use crate::statements::keyed_lookups::table::column_reference;
use sqlparser::ast::{
    Expr, Query, Select, SelectItem, SelectItemQualifiedWildcardKind, TableFactor, Visitor,
};
use std::ops::ControlFlow;
mod dependencies;
mod outputs;
mod qualified;
pub(super) use dependencies::LateralDependencies;
pub(in super::super) use dependencies::RowDependencies;
use dependencies::RowDependency;
pub(super) use outputs::preceding_column;
use outputs::OutputUses;

pub(super) fn dependencies(
    factor: &TableFactor,
    prefix: &Scope,
    ancestors: &[Scope],
    outer: &[Scope],
) -> LateralDependencies {
    let mut references = References {
        prefix,
        ancestors,
        outer,
        nested: WildcardOwners::default(),
        candidates: RowDependencies::default(),
        outputs: OutputUses::for_factor(factor),
        query_depth: 0,
    };
    let _ = factor.visit_erased(&mut references);
    references.outputs.finish(references.candidates)
}

struct References<'a> {
    prefix: &'a Scope,
    ancestors: &'a [Scope],
    outer: &'a [Scope],
    nested: WildcardOwners,
    candidates: RowDependencies,
    outputs: OutputUses,
    query_depth: usize,
}

impl References<'_> {
    fn qualified(&mut self, qualifier: &str, column: Option<&str>) {
        if self.nested.contains(qualifier) {
            return;
        }
        let scopes = std::iter::once(self.prefix)
            .chain(self.ancestors.iter().rev())
            .chain(self.outer.iter().rev());
        qualified::collect(scopes, qualifier, column, &mut self.candidates);
    }

    fn bare(&mut self, column: &str) {
        let scopes = std::iter::once(self.prefix).chain(self.ancestors.iter().rev());
        let mut visible = scopes.clone().chain(self.outer.iter().rev());
        for scope in visible.clone() {
            if preceding_column(scope, column, &mut self.candidates) {
                return;
            }
        }
        let qualifier = relation_part_key(column);
        if self.nested.contains(&qualifier) {
            return;
        }
        if visible.any(|scope| scope.bindings.contains_key(&qualifier)) {
            self.qualified(&qualifier, None);
            return;
        }
        for scope in scopes {
            self.candidates
                .extend(scope.candidates.iter().copied().map(RowDependency::from));
            for output in scope.join_outputs.values() {
                self.candidates
                    .extend(output.candidates.iter().copied().map(RowDependency::from));
            }
            self.candidates.extend(
                scope
                    .lateral_outputs
                    .values()
                    .flat_map(|output| output.all.iter().cloned()),
            );
        }
    }
}

impl Visitor for References<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        self.query_depth += 1;
        self.nested.enter_query(query);
        self.outputs.add_order_labels(query, self.query_depth == 1);
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.query_depth -= 1;
        self.nested.leave_query();
        ControlFlow::Continue(())
    }

    fn pre_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        self.nested.enter_select(select);
        self.outputs.add_distinct_labels(select);
        self.outputs.add_group_labels(select, &self.nested);
        for item in &select.projection {
            if let SelectItem::QualifiedWildcard(
                SelectItemQualifiedWildcardKind::ObjectName(name),
                _,
            ) = item
            {
                self.qualified(&local_relation_key(name), None);
            }
        }
        ControlFlow::Continue(())
    }

    fn post_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        self.nested.leave_select(select);
        ControlFlow::Continue(())
    }

    fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        self.nested.enter_factor(factor);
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
        self.outputs.enter(expr, &mut self.candidates);
        self.nested.enter_expression(expr);
        match expr {
            Expr::Identifier(name) if !self.outputs.labels.contains(&std::ptr::from_ref(expr)) => {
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
            Expr::QualifiedWildcard(name, _) => self.qualified(&local_relation_key(name), None),
            Expr::Function(function) => {
                if self.query_depth == 1 {
                    self.outputs.include_row_function(expr, function);
                }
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
        ControlFlow::Continue(())
    }
}
