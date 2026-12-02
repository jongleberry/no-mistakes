use super::super::super::query::outputs::wildcard_owners::{
    factor_wildcards, function_wildcards, local_relation_key, WildcardOwners,
};
use crate::erased_visit::VisitErased;
use crate::idents::{ident_key, relation_part_key};
use sqlparser::ast::{
    Expr, Function, FunctionArguments, Query, Select, TableFactor, Visit, Visitor,
};
use std::ops::ControlFlow;

fn has_reference(input: &impl Visit) -> bool {
    has_reference_matching(input, None)
}

fn has_current_reference(input: &impl Visit, current: &WildcardOwners) -> bool {
    has_reference_matching(input, Some(current))
}

fn has_reference_matching(input: &impl Visit, current: Option<&WildcardOwners>) -> bool {
    input
        .visit_erased(&mut OuterReference {
            owners: WildcardOwners::default(),
            current,
        })
        .is_break()
}

struct OuterReference<'a> {
    owners: WildcardOwners,
    current: Option<&'a WildcardOwners>,
}

impl OuterReference<'_> {
    fn matches(&self, qualifier: &str) -> bool {
        !self.owners.contains(qualifier)
            && self
                .current
                .is_none_or(|current| current.contains(qualifier))
    }
}

impl Visitor for OuterReference<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        self.owners.enter_query(query);
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.owners.leave_query();
        ControlFlow::Continue(())
    }

    fn pre_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        self.owners.enter_select(select);
        ControlFlow::Continue(())
    }

    fn post_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        self.owners.leave_select(select);
        ControlFlow::Continue(())
    }

    fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        self.owners.enter_factor(factor);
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
            Expr::Identifier(_)
                if !self.owners.in_query()
                    && self.current.is_none_or(WildcardOwners::has_inputs) =>
            {
                return ControlFlow::Break(());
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
        || current_argument(function, current)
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
        || WildcardOwners::default().uses_outside_wildcard(function) == Some(true)
        || function.filter.as_deref().is_some_and(has_reference)
}

pub(super) fn current_argument(function: &Function, current: &WildcardOwners) -> bool {
    let owned = |expr: &Expr| has_current_reference(expr, current);
    if !function.within_group.is_empty() {
        return function.within_group.iter().any(|item| owned(&item.expr))
            || function.filter.as_deref().is_some_and(owned);
    }
    matches!(&function.args, FunctionArguments::List(list) if has_current_reference(list, current))
        || current.uses_outside_wildcard(function) == Some(false)
        || function.filter.as_deref().is_some_and(owned)
}

#[cfg(test)]
mod tests;
