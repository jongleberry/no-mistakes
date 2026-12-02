use super::{OutputUses, RowDependencies};
use crate::fx::FxHashSet;
use crate::statements::keyed_lookups::{
    select_item_expr,
    table::{derived_columns, output_label},
};
use sqlparser::ast::{
    GroupByExpr, Query, Select, SelectItem, SelectItemQualifiedWildcardKind, TableFactor,
};

fn can_separate_wildcards(factor: &TableFactor, query: &Query, select: &Select) -> bool {
    matches!(factor, TableFactor::Derived { alias, .. }
        if alias.as_ref().is_none_or(|alias| alias.columns.is_empty()))
        && query.order_by.is_none()
        && select.distinct.is_none()
        && matches!(&select.group_by, GroupByExpr::Expressions(items, modifiers)
            if items.is_empty() && modifiers.is_empty())
        && select.projection.iter().all(|item| match item {
            SelectItem::QualifiedWildcard(
                SelectItemQualifiedWildcardKind::ObjectName(_),
                options,
            ) => *options == Default::default(),
            _ => select_item_expr(item).is_some(),
        })
}

impl OutputUses {
    pub(in super::super) fn for_factor(factor: &TableFactor) -> Self {
        let TableFactor::Derived { subquery, .. } = factor else {
            return Self::default();
        };
        let Some(select) = subquery.body.as_select() else {
            return Self::default();
        };
        let (names, wildcard_columns) = match derived_columns(factor) {
            Some(names) => (names, None),
            None if can_separate_wildcards(factor, subquery, select) => (
                select.projection.iter().filter_map(output_label).collect(),
                Some(RowDependencies::default()),
            ),
            None => return Self::default(),
        };
        let unique: FxHashSet<_> = names.iter().collect();
        if unique.len() != names.len()
            || select
                .projection
                .iter()
                .filter_map(select_item_expr)
                .count()
                != names.len()
        {
            return Self::default();
        }
        let projection = select
            .projection
            .iter()
            .filter_map(select_item_expr)
            .map(std::ptr::from_ref)
            .zip(names)
            .collect();
        Self {
            projection,
            wildcard_columns,
            root_select: Some(std::ptr::from_ref(select)),
            ..Self::default()
        }
    }
}
