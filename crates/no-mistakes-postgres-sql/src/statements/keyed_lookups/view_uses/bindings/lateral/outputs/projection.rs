use super::{OutputUses, RowDependencies};
use crate::fx::FxHashSet;
use crate::output_label::{query_select_labels_with_ctes, EnclosingColumnName};
use crate::statements::keyed_lookups::{
    query::{cte_scope::CteResolver, selects_rows},
    select_item_expr,
    table::query_columns,
};
use sqlparser::ast::{
    Expr, GroupByExpr, Select, SelectItem, SelectItemQualifiedWildcardKind, SetExpr, TableFactor,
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
    pub(in super::super) fn is_root_select(&self, select: &Select) -> bool {
        self.root_select == Some(std::ptr::from_ref(select))
    }

    pub(super) fn track_direct_grouping(
        &mut self,
        select: &Select,
        expression: &Expr,
        selects_rows: bool,
        is_grouping: bool,
    ) {
        if is_grouping && !selects_rows && self.is_root_select(select) {
            self.direct_grouping.insert(std::ptr::from_ref(expression));
        }
    }

    pub(in super::super) fn for_factor(
        factor: &TableFactor,
        outer_ctes: &dyn CteResolver,
        outer_columns: EnclosingColumnName<'_>,
    ) -> Self {
        let TableFactor::Derived {
            subquery, alias, ..
        } = factor
        else {
            return Self::default();
        };
        let cte_output = |name: &str| {
            outer_ctes
                .resolve(name)
                .and_then(|entry| entry.single_output.clone())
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
        let fallback = || Self {
            projection_depth,
            inherited_limits: inherited_limits.clone(),
            factor_queries: factor_queries.clone(),
            ..Self::default()
        };
        let (projection, wildcard_columns, root_select) = match query.body.as_ref() {
            SetExpr::Select(select) => {
                let (names, wildcard_columns) = match query_columns(
                    subquery,
                    alias.as_ref(),
                    Some(&cte_output),
                    Some(outer_columns),
                ) {
                    Some(names) => (names, None),
                    None if !(has_order && limits) && can_separate_wildcards(factor, select) => (
                        query_select_labels_with_ctes(
                            query,
                            select,
                            Some(&cte_output),
                            Some(outer_columns),
                        )
                        .into_iter()
                        .flatten()
                        .collect(),
                        Some(RowDependencies::default()),
                    ),
                    None => return fallback(),
                };
                if select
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
                (
                    projection,
                    wildcard_columns,
                    Some(std::ptr::from_ref(select.as_ref())),
                )
            }
            SetExpr::Values(values) if !limits && !has_order => {
                let Some(names) = query_columns(
                    subquery,
                    alias.as_ref(),
                    Some(&cte_output),
                    Some(outer_columns),
                ) else {
                    return fallback();
                };
                if !values.rows.iter().all(|row| row.len() == names.len()) {
                    return fallback();
                }
                let projection = values
                    .rows
                    .iter()
                    .flat_map(|row| {
                        row.iter()
                            .map(std::ptr::from_ref)
                            .zip(names.iter().cloned())
                    })
                    .collect();
                (projection, None, None)
            }
            _ => return fallback(),
        };
        Self {
            projection,
            wildcard_columns,
            root_select,
            projection_depth,
            inherited_limits,
            factor_queries,
            ..Self::default()
        }
    }
}
