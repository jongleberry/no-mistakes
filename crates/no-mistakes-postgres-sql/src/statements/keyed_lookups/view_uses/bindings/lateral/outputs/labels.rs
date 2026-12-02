use super::OutputUses;
use crate::fx::FxHashMap;
use crate::idents::{ident_key, unwrap_expr};
use crate::statements::keyed_lookups::{select_item_expr, table::output_label};
use sqlparser::ast::{Distinct, Expr, GroupByExpr, OrderByKind, Query, Select, Value};

impl OutputUses {
    pub(in super::super) fn add_order_labels(&mut self, query: &Query) {
        let limits_rows = query.limit_clause.is_some() || query.fetch.is_some();
        if let Some(select) = query
            .body
            .as_select()
            .filter(|select| limits_rows || matches!(select.distinct, Some(Distinct::On(_))))
        {
            self.add_group_ordinals(select);
            if matches!(select.distinct, Some(Distinct::Distinct)) {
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
        if let Some((items, select)) =
            items.zip(crate::output_label::leftmost_output(&query.body).as_select())
        {
            let selects_rows = limits_rows || matches!(select.distinct, Some(Distinct::On(_)));
            self.add_labels(select, items.iter().map(|item| &item.expr), selects_rows);
        }
    }

    fn add_group_ordinals(&mut self, select: &Select) {
        if let GroupByExpr::Expressions(items, _) = &select.group_by {
            self.shared_outputs.extend(
                items
                    .iter()
                    .map(unwrap_expr)
                    .filter_map(output_ordinal)
                    .filter_map(|index| select.projection.get(index))
                    .filter_map(select_item_expr)
                    .map(std::ptr::from_ref),
            );
        }
    }

    pub(in super::super) fn add_distinct_labels(&mut self, select: &Select) {
        if let Some(Distinct::On(items)) = &select.distinct {
            self.add_labels(select, items.iter(), true);
        }
    }

    fn add_labels<'a>(
        &mut self,
        select: &Select,
        expressions: impl Iterator<Item = &'a Expr>,
        selects_rows: bool,
    ) {
        let labels: FxHashMap<_, _> = select
            .projection
            .iter()
            .enumerate()
            .filter_map(|(index, item)| output_label(item).map(|name| (name, index)))
            .collect();
        for expression in expressions.map(unwrap_expr) {
            let ordinal = match expression {
                Expr::Identifier(name) => {
                    let Some(&index) = labels.get(&ident_key(name)) else {
                        continue;
                    };
                    self.labels.insert(std::ptr::from_ref(expression));
                    Some(index)
                }
                _ => output_ordinal(expression),
            };
            if selects_rows {
                self.shared_outputs.extend(
                    ordinal
                        .and_then(|index| select.projection.get(index))
                        .and_then(select_item_expr)
                        .map(std::ptr::from_ref),
                );
            }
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
    number.parse::<usize>().ok()?.checked_sub(1)
}
