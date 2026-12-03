use super::OutputUses;
use crate::fx::FxHashMap;
use crate::idents::{ident_key, unwrap_expr};
use crate::output_label::{
    leftmost_output, query_projection_labels_with_ctes, query_select_labels_with_ctes,
    select_projection_labels_with_ctes, SingleOutput,
};
use crate::statements::keyed_lookups::{
    conditions::literal_condition, grouping::grouping_keys,
    query::outputs::wildcard_owners::WildcardOwners, select_item_expr,
};
use sqlparser::ast::{Distinct, Expr, GroupByExpr, OrderByKind, Query, Select, Value};

type CteOutput<'a> = &'a dyn Fn(&str) -> Option<SingleOutput>;

impl OutputUses {
    pub(in super::super) fn add_order_labels(
        &mut self,
        query: &Query,
        outer_ctes: Option<CteOutput<'_>>,
    ) {
        let limits_rows = crate::statements::keyed_lookups::query::chain_selects_rows(query)
            || self.inherited_limits.contains(&std::ptr::from_ref(query));
        let selection = leftmost_output(&query.body).as_select();
        if let Some(select) = selection.filter(|select| {
            limits_rows
                || select
                    .having
                    .as_ref()
                    .is_some_and(|condition| literal_condition(condition) != Some(true))
                || matches!(select.distinct, Some(Distinct::On(_)))
        }) {
            self.row_selecting_groups.insert(std::ptr::from_ref(select));
            if limits_rows && matches!(select.distinct, Some(Distinct::Distinct)) {
                self.shared_outputs.extend(
                    select
                        .projection
                        .iter()
                        .filter_map(select_item_expr)
                        .map(std::ptr::from_ref),
                );
            }
        }
        let items = query.order_by.as_ref().and_then(|order| match &order.kind {
            OrderByKind::Expressions(items) => Some(items),
            _ => None,
        });
        if let Some((items, select)) = items.zip(selection) {
            let selects_rows = limits_rows || matches!(select.distinct, Some(Distinct::On(_)));
            if self.factor_queries.contains(&std::ptr::from_ref(query)) && !selects_rows {
                let may_create_group = select.having.is_none()
                    && matches!(&select.group_by, GroupByExpr::Expressions(keys, modifiers)
                        if keys.is_empty() && modifiers.is_empty());
                self.sort_only.extend(
                    items
                        .iter()
                        .map(|item| (std::ptr::from_ref(&item.expr), may_create_group)),
                );
            }
            let labels = query_projection_labels_with_ctes(query, outer_ctes, None)
                .unwrap_or_else(|| query_select_labels_with_ctes(query, select, outer_ctes, None));
            self.add_labels(
                select,
                items.iter().map(|item| &item.expr),
                selects_rows,
                None,
                labels,
            );
        }
    }

    pub(in super::super) fn add_group_labels(
        &mut self,
        select: &Select,
        owners: &WildcardOwners,
        outer_ctes: Option<CteOutput<'_>>,
    ) {
        if let GroupByExpr::Expressions(items, _) = &select.group_by {
            let selects_rows = self
                .row_selecting_groups
                .remove(&std::ptr::from_ref(select));
            self.add_labels(
                select,
                grouping_keys(items).into_iter(),
                selects_rows,
                Some(owners),
                select_projection_labels_with_ctes(select, outer_ctes),
            );
        }
    }

    pub(in super::super) fn add_distinct_labels(
        &mut self,
        select: &Select,
        outer_ctes: Option<CteOutput<'_>>,
    ) {
        if let Some(Distinct::On(items)) = &select.distinct {
            self.add_labels(
                select,
                items.iter(),
                true,
                None,
                select_projection_labels_with_ctes(select, outer_ctes),
            );
        }
    }

    fn add_labels<'a>(
        &mut self,
        select: &Select,
        expressions: impl Iterator<Item = &'a Expr>,
        selects_rows: bool,
        grouping_inputs: Option<&WildcardOwners>,
        labels: Vec<Option<String>>,
    ) {
        let labels: FxHashMap<_, _> = labels
            .into_iter()
            .enumerate()
            .filter_map(|(index, label)| label.map(|name| (name, index)))
            .collect();
        for expression in expressions.map(unwrap_expr) {
            let mut guards = Vec::new();
            let ordinal = match expression {
                Expr::Identifier(name) => {
                    let key = ident_key(name);
                    labels.get(&key).copied().and_then(|index| {
                        let can_bind_input = match grouping_inputs
                            .map(|inputs| (inputs, inputs.current_column_exists(&key)))
                        {
                            Some((_, Some(true))) => return None,
                            Some((inputs, None)) => {
                                guards = inputs.current_missing_columns(&key);
                                guards.is_empty()
                            }
                            _ => false,
                        };
                        if can_bind_input {
                            self.track_direct_grouping(select, expression, selects_rows, true);
                        } else {
                            self.labels.insert(std::ptr::from_ref(expression));
                        }
                        Some(index)
                    })
                }
                _ => output_ordinal(expression),
            };
            let projection = ordinal
                .and_then(|index| select.projection.get(index))
                .and_then(select_item_expr)
                .map(std::ptr::from_ref);
            if ordinal.is_none() {
                self.track_direct_grouping(
                    select,
                    expression,
                    selects_rows,
                    grouping_inputs.is_some(),
                );
            }
            if let Some(projection) = projection {
                if guards.is_empty() {
                    if selects_rows {
                        self.shared_outputs.insert(projection);
                    } else if grouping_inputs.is_some() {
                        self.grouping_outputs.insert(projection);
                    }
                } else {
                    let map = if selects_rows {
                        &mut self.conditional_shared_outputs
                    } else {
                        &mut self.conditional_grouping_outputs
                    };
                    map.entry(projection).or_default().push(guards);
                }
            }
        }
    }
    fn track_direct_grouping(
        &mut self,
        select: &Select,
        expression: &Expr,
        selects_rows: bool,
        is_grouping: bool,
    ) {
        if is_grouping && !selects_rows && self.root_select == Some(std::ptr::from_ref(select)) {
            self.direct_grouping.insert(std::ptr::from_ref(expression));
        }
    }
}

fn output_ordinal(expression: &Expr) -> Option<usize> {
    let Expr::Value(value) = expression else {
        return None;
    };
    let Value::Number(number, _) = &value.value else {
        return None;
    };
    let number = crate::numeric_literal::integer(number).ok()?;
    usize::try_from(number.checked_sub(1)?).ok()
}
