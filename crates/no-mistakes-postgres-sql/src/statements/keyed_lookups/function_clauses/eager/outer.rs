use super::super::super::query::outputs::wildcard_owners::{
    factor_wildcards, function_wildcards, local_relation_key, WildcardOwners,
};
use crate::erased_visit::VisitErased;
use crate::fx::FxHashSet;
use crate::idents::{dot_field_names, ident_key, relation_part_key};
use sqlparser::ast::{
    Expr, Function, FunctionArguments, Query, Select, TableFactor, Visit, Visitor,
};
use std::ops::ControlFlow;

mod labels;
mod scope;
pub(in crate::statements::keyed_lookups) use scope::belongs_to_root_select;
use scope::ReferenceScope;

fn has_reference(input: &impl Visit) -> bool {
    has_scoped_reference(input, ReferenceScope::Outside)
}

fn has_current_reference(
    input: &impl Visit,
    current: &WildcardOwners,
    enclosing: Option<&WildcardOwners>,
) -> bool {
    has_scoped_reference(input, ReferenceScope::Visible(current, enclosing))
}

fn has_scoped_reference(input: &impl Visit, scope: ReferenceScope<'_>) -> bool {
    input
        .visit_erased(&mut OuterReference {
            owners: WildcardOwners::default(),
            scope,
            fields: FxHashSet::default(),
            output_names: FxHashSet::default(),
        })
        .is_break()
}

struct OuterReference<'a> {
    owners: WildcardOwners,
    scope: ReferenceScope<'a>,
    fields: FxHashSet<*const Expr>,
    output_names: FxHashSet<*const Expr>,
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
        self.output_names.extend(labels::query_target_names(query));
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.owners.leave_query();
        ControlFlow::Continue(())
    }

    fn pre_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        self.owners.enter_select(select);
        self.output_names
            .extend(labels::select_target_names(select));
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

pub(in crate::statements::keyed_lookups) fn belongs_to_current_select(
    function: &Function,
    current: &WildcardOwners,
) -> bool {
    function.over.is_some()
        || !qualified_outer_argument(function)
        || current_argument(function, current, None)
}

pub(super) fn qualified_outer_argument(function: &Function) -> bool {
    if !function.within_group.is_empty() {
        return function
            .within_group
            .iter()
            .any(|item| has_reference(&item.expr))
            || function.filter.as_deref().is_some_and(has_reference);
    }
    matches!(&function.args, FunctionArguments::List(list) if has_reference(list))
        || WildcardOwners::default().uses_outside_wildcard(function, None) == Some(true)
        || function.filter.as_deref().is_some_and(has_reference)
}

pub(super) fn current_argument(
    function: &Function,
    current: &WildcardOwners,
    enclosing: Option<&WildcardOwners>,
) -> bool {
    let local_filter = function
        .filter
        .as_deref()
        .is_some_and(|expr| current.uses_local_row(expr, enclosing));
    if !function.within_group.is_empty() {
        return local_filter
            || function
                .within_group
                .iter()
                .any(|item| has_current_reference(&item.expr, current, enclosing));
    }
    matches!(&function.args, FunctionArguments::List(list) if has_current_reference(list, current, enclosing))
        || current.uses_outside_wildcard(function, enclosing) == Some(false)
        || local_filter
}

#[cfg(test)]
mod tests;
