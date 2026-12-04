use super::super::super::query::{
    cte_scope::{CteScope, ScopedCtes},
    outputs::wildcard_owners::{
        factor_wildcards, function_wildcards, local_relation_key, projection_wildcards,
        WildcardOwners,
    },
};
use crate::erased_visit::VisitErased;
use crate::fx::FxHashSet;
use crate::idents::{dot_field_names, ident_key, relation_part_key};
use sqlparser::ast::{Expr, Query, Select, TableFactor, Visit, Visitor};
use std::ops::ControlFlow;

mod labels;
mod scope;
use scope::ReferenceScope;
pub(in crate::statements::keyed_lookups) use scope::{
    belongs_to_current_select, belongs_to_root_select,
};
pub(super) use scope::{current_argument, qualified_outer_argument};

fn has_scoped_reference(input: &impl Visit, scope: ReferenceScope<'_>) -> bool {
    input
        .visit_erased(&mut OuterReference {
            owners: WildcardOwners::default(),
            scope,
            fields: FxHashSet::default(),
            output_names: FxHashSet::default(),
            ctes: Vec::new(),
        })
        .is_break()
}

struct OuterReference<'a> {
    owners: WildcardOwners,
    scope: ReferenceScope<'a>,
    fields: FxHashSet<*const Expr>,
    output_names: FxHashSet<*const Expr>,
    ctes: Vec<CteScope>,
}

impl OuterReference<'_> {
    fn matches(&self, qualifier: &str) -> bool {
        !self.owners.contains(qualifier) && self.scope.includes_qualifier(qualifier)
    }
}

impl Visitor for OuterReference<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        self.owners.enter_query(query);
        let ctes = ScopedCtes::new(&self.ctes, &());
        let outer_single = |name: &str| ctes.single_output(name);
        self.output_names
            .extend(labels::query_target_names(query, Some(&outer_single)));
        self.ctes
            .push(CteScope::new_with_outer(query, Some(&outer_single)));
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        self.ctes.pop();
        if let Some(parent) = self.ctes.last_mut() {
            parent.finish_child(std::ptr::from_ref(query));
        }
        self.owners.leave_query();
        ControlFlow::Continue(())
    }

    fn pre_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        self.owners.enter_select(select);
        if projection_wildcards(&select.projection)
            .any(|name| self.matches(&local_relation_key(name)))
        {
            return ControlFlow::Break(());
        }
        let ctes = ScopedCtes::new(&self.ctes, &());
        let outer_single = |name: &str| ctes.single_output(name);
        self.output_names
            .extend(labels::select_target_names(select, Some(&outer_single)));
        ControlFlow::Continue(())
    }

    fn post_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        self.owners.leave_select(select);
        ControlFlow::Continue(())
    }

    fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        self.owners.enter_factor(factor);
        self.fields.extend(
            crate::idents::table_factor_named_argument_labels(factor).map(std::ptr::from_ref),
        );
        if factor_wildcards(factor).any(|name| self.matches(&local_relation_key(name))) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }

    fn post_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        self.owners.leave_factor(factor);
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        self.owners.enter_expression(expr);
        let qualifier = match expr {
            Expr::Identifier(name) => {
                let matches = !self.fields.remove(&std::ptr::from_ref(expr))
                    && !self.output_names.remove(&std::ptr::from_ref(expr))
                    && self.scope.includes_column(&ident_key(name), &self.owners);
                return if matches {
                    ControlFlow::Break(())
                } else {
                    ControlFlow::Continue(())
                };
            }
            Expr::CompoundFieldAccess { access_chain, .. } => {
                self.fields
                    .extend(dot_field_names(access_chain).map(std::ptr::from_ref));
                return ControlFlow::Continue(());
            }
            Expr::CompoundIdentifier(parts) => {
                let Some((_, prefix)) = parts.split_last() else {
                    return ControlFlow::Continue(());
                };
                let prefix = if prefix.len() == 3 {
                    &prefix[1..]
                } else {
                    prefix
                };
                prefix
                    .iter()
                    .map(|part| relation_part_key(&ident_key(part)))
                    .collect::<Vec<_>>()
                    .join(".")
            }
            Expr::QualifiedWildcard(name, _) => local_relation_key(name),
            Expr::Function(function) => {
                self.fields
                    .extend(crate::idents::named_argument_labels(function).map(std::ptr::from_ref));
                return if function_wildcards(function)
                    .any(|name| self.matches(&local_relation_key(name)))
                {
                    ControlFlow::Break(())
                } else {
                    ControlFlow::Continue(())
                };
            }
            _ => return ControlFlow::Continue(()),
        };
        if self.matches(&qualifier) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }

    fn post_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        self.owners.leave_expression(expr);
        ControlFlow::Continue(())
    }
}

#[cfg(test)]
mod tests;
