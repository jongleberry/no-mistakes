use super::{OutputUses, RowDependencies};
use crate::fx::FxHashSet;
use crate::statements::keyed_lookups::{
    query::selects_rows,
    select_item_expr,
    table::{derived_columns, output_label},
};
use sqlparser::ast::{
    GroupByExpr, Select, SelectItem, SelectItemQualifiedWildcardKind, SetExpr, TableFactor,
};

fn can_separate_wildcards(factor: &TableFactor, select: &Select) -> bool {
    matches!(factor, TableFactor::Derived { alias, .. }
        if alias.as_ref().is_none_or(|alias| alias.columns.is_empty()))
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
        let mut query = subquery.as_ref();
        let mut projection_depth = 1;
        let mut has_order = query.order_by.is_some();
        let mut limits = selects_rows(query);
        let mut inherited_limits = FxHashSet::default();
        let mut factor_queries = FxHashSet::default();
        factor_queries.insert(std::ptr::from_ref(query));
        while let SetExpr::Query(inner) = query.body.as_ref() {
            query = inner;
            factor_queries.insert(std::ptr::from_ref(query));
            projection_depth += 1;
            has_order |= query.order_by.is_some();
            if limits {
                inherited_limits.insert(std::ptr::from_ref(query));
            }
            limits |= selects_rows(query);
        }
        let Some(select) = query.body.as_select() else {
            return Self {
                factor_queries,
                ..Self::default()
            };
        };
        let fallback = || Self {
            projection_depth,
            inherited_limits: inherited_limits.clone(),
            factor_queries: factor_queries.clone(),
            ..Self::default()
        };
        let (names, wildcard_columns) = match derived_columns(factor) {
            Some(names) => (names, None),
            None if !has_order && can_separate_wildcards(factor, select) => (
                select
                    .projection
                    .iter()
                    .filter_map(|item| output_label(item, &select.from))
                    .collect(),
                Some(RowDependencies::default()),
            ),
            None => return fallback(),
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
            return fallback();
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
            projection_depth,
            inherited_limits,
            factor_queries,
            ..Self::default()
        }
    }
}
