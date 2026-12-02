use super::{function_wildcards, has_scoped_reference, local_relation_key, WildcardOwners};
use crate::idents::relation_part_key;
use sqlparser::ast::{Expr, Function, FunctionArguments};

#[derive(Clone, Copy)]
pub(super) enum ReferenceScope<'a> {
    Outside,
    Visible(&'a WildcardOwners, Option<&'a WildcardOwners>),
    AtRoot(&'a WildcardOwners, bool),
}

impl ReferenceScope<'_> {
    pub(super) fn includes_qualifier(self, qualifier: &str) -> bool {
        match self {
            Self::Outside => true,
            Self::Visible(current, _) => current.contains(qualifier),
            Self::AtRoot(current, root) => current.qualifier_is_at_root(qualifier) == Some(root),
        }
    }
}

impl ReferenceScope<'_> {
    pub(super) fn includes_column(self, column: &str, inner: &WildcardOwners) -> bool {
        let qualifier = relation_part_key(column);
        let may_refer_outside = !inner.contains_column(column)
            && !inner.has_unknown_columns()
            && !inner.contains(&qualifier);
        match self {
            Self::Outside => may_refer_outside,
            Self::Visible(current, enclosing) => {
                may_refer_outside
                    && (current.contains_column(column)
                        || current.has_unknown_columns()
                        || current.contains(&qualifier)
                            && enclosing.is_none_or(|scope| !scope.contains_column(column)))
            }
            Self::AtRoot(current, root) => {
                !inner.contains_column(column)
                    && !inner.has_unknown_columns()
                    && current.column_is_at_root(column).or_else(|| {
                        let qualifier = relation_part_key(column);
                        (!inner.contains(&qualifier))
                            .then(|| current.qualifier_is_at_root(&qualifier))
                            .flatten()
                    }) == Some(root)
            }
        }
    }
}

pub(in crate::statements::keyed_lookups) fn belongs_to_root_select(
    function: &Function,
    current: &WildcardOwners,
) -> bool {
    function.over.is_none()
        && argument_references(function, ReferenceScope::AtRoot(current, true))
        && !argument_references(function, ReferenceScope::AtRoot(current, false))
}

fn argument_references(function: &Function, scope: ReferenceScope<'_>) -> bool {
    let includes = |expr: &Expr| has_scoped_reference(expr, scope);
    let filter = function.filter.as_deref().is_some_and(includes);
    if !function.within_group.is_empty() {
        return filter
            || function
                .within_group
                .iter()
                .any(|item| includes(&item.expr));
    }
    filter
        || matches!(&function.args, FunctionArguments::List(list) if has_scoped_reference(list, scope))
        || function_wildcards(function)
            .any(|name| scope.includes_qualifier(&local_relation_key(name)))
}
