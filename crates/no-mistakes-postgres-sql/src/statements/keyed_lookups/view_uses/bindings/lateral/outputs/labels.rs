use super::OutputUses;
use crate::fx::FxHashMap;
use crate::idents::{ident_key, unwrap_expr};
use crate::statements::keyed_lookups::{select_item_expr, table::output_label};
use sqlparser::ast::{Distinct, Expr, OrderByKind, Query, Select, Value};

impl OutputUses {
    pub(in super::super) fn add_order_labels(&mut self, query: &Query) {
        if let Some(select) = query.body.as_select().filter(|select| {
            matches!(select.distinct, Some(Distinct::Distinct))
                && (query.limit_clause.is_some() || query.fetch.is_some())
        }) {
            self.shared_outputs.extend(
                select
                    .projection
                    .iter()
                    .filter_map(select_item_expr)
                    .map(std::ptr::from_ref),
            );
        }
        let items = query.order_by.as_ref().and_then(|order| match &order.kind {
            OrderByKind::Expressions(items) => Some(items),
            _ => None,
        });
        if let Some((items, select)) =
            items.zip(crate::output_label::leftmost_output(&query.body).as_select())
        {
            let selects_rows = query.limit_clause.is_some()
                || query.fetch.is_some()
                || matches!(select.distinct, Some(Distinct::On(_)));
            self.add_labels(select, items.iter().map(|item| &item.expr), selects_rows);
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
                Expr::Value(value) => match &value.value {
                    Value::Number(number, _) => number
                        .parse::<usize>()
                        .ok()
                        .and_then(|position| position.checked_sub(1)),
                    _ => None,
                },
                _ => None,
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
