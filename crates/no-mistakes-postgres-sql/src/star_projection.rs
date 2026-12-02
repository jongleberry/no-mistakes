use crate::erased_visit::VisitErased;
use crate::fx::{FxHashMap, FxHashSet};
use crate::idents::{ident_key, object_name_key};
use sqlparser::ast::{
    Distinct, OrderByExpr, OrderByKind, Query, Select, SelectItem, SetExpr, SetOperator,
    SetQuantifier, TableFactor, TableWithJoins, Visitor,
};
use std::ops::ControlFlow;

mod shadow;
mod whole_row;
pub use whole_row::WholeRowUses;

pub fn query_order(query: &Query) -> &[OrderByExpr] {
    match query.order_by.as_ref().map(|order| &order.kind) {
        Some(OrderByKind::Expressions(exprs)) => exprs,
        _ => &[],
    }
}

#[derive(Default)]
struct Uses {
    references: usize,
    narrowed: usize,
}

struct CteUses {
    counts: FxHashMap<String, Uses>,
    order_by: FxHashMap<*const Select, WholeRowUses>,
}

impl Visitor for CteUses {
    type Break = ();

    fn pre_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        let mut whole_rows = None;
        visit_unaliased_factors(&select.from, &mut |factor| {
            let Some((name, alias)) = cte_reference(factor) else {
                return;
            };
            if let Some(uses) = self.counts.get_mut(&name) {
                let whole_rows = whole_rows.get_or_insert_with(|| {
                    self.order_by
                        .remove(&(select as *const Select))
                        .unwrap_or_else(|| WholeRowUses::in_select(select, false, &[]))
                });
                if whole_rows.narrows(Some(&alias)) {
                    uses.narrowed += 1;
                }
            }
        });
        ControlFlow::Continue(())
    }

    fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        if let Some((name, _)) = cte_reference(factor) {
            if let Some(uses) = self.counts.get_mut(&name) {
                uses.references += 1;
            }
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        self.count_table_arms(&query.body);
        if let SetExpr::Select(select) = query.body.as_ref() {
            let order = query_order(query);
            if !order.is_empty() {
                self.order_by.insert(
                    select.as_ref(),
                    WholeRowUses::in_select(select, false, order),
                );
            }
        }
        ControlFlow::Continue(())
    }
}

impl CteUses {
    fn count_table_arms(&mut self, expr: &SetExpr) {
        match expr {
            SetExpr::Table(table) if table.schema_name.is_none() => {
                if let Some(uses) = table
                    .table_name
                    .as_ref()
                    .and_then(|name| self.counts.get_mut(&ident_key(name)))
                {
                    uses.references += 1;
                }
            }
            SetExpr::SetOperation { left, right, .. } => {
                self.count_table_arms(left);
                self.count_table_arms(right);
            }
            _ => {}
        }
    }
}

fn visit_unaliased_factors(from: &[TableWithJoins], visit: &mut impl FnMut(&TableFactor)) {
    for factor in from.iter().flat_map(|table| {
        std::iter::once(&table.relation).chain(table.joins.iter().map(|join| &join.relation))
    }) {
        if let TableFactor::NestedJoin {
            table_with_joins,
            alias: None,
        } = factor
        {
            visit_unaliased_factors(std::slice::from_ref(table_with_joins), visit);
        } else {
            visit(factor);
        }
    }
}

fn cte_reference(factor: &TableFactor) -> Option<(String, String)> {
    let TableFactor::Table {
        name,
        alias,
        args: None,
        ..
    } = factor
    else {
        return None;
    };
    if name.0.len() != 1 {
        return None;
    }
    let name = object_name_key(name);
    let alias = alias
        .as_ref()
        .map_or_else(|| name.clone(), |alias| ident_key(&alias.name));
    Some((name, alias))
}

pub fn narrowed_ctes(query: &Query) -> FxHashSet<String> {
    let Some(with) = query.with.as_ref().filter(|with| !with.recursive) else {
        return FxHashSet::default();
    };
    let mut uses = CteUses {
        counts: with
            .cte_tables
            .iter()
            .map(|cte| (ident_key(&cte.alias.name), Uses::default()))
            .collect(),
        order_by: FxHashMap::default(),
    };
    let _ = query.visit_erased(&mut uses);
    uses.counts
        .into_iter()
        .filter_map(|(name, uses)| {
            (uses.references > 0 && uses.references == uses.narrowed).then_some(name)
        })
        .collect()
}

pub fn visible_items(select: &Select, narrowed: bool) -> impl Iterator<Item = &SelectItem> {
    let narrowed = narrowed && !matches!(select.distinct, Some(Distinct::Distinct));
    select.projection.iter().filter(move |item| {
        !narrowed
            || !matches!(
                item,
                SelectItem::Wildcard(_) | SelectItem::QualifiedWildcard(..)
            )
    })
}

pub fn keeps_narrowing(op: &SetOperator, quantifier: &SetQuantifier) -> bool {
    matches!(
        (op, quantifier),
        (
            SetOperator::Union,
            SetQuantifier::All | SetQuantifier::AllByName
        )
    )
}
