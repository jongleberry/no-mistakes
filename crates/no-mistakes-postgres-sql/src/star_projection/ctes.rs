use super::{query_order, WholeRowUses};
use crate::erased_visit::VisitErased;
use crate::fx::{FxHashMap, FxHashSet};
use crate::idents::ident_key;
use sqlparser::ast::{OrderByExpr, Query, Select, TableFactor, TableWithJoins, Visitor};
use std::ops::ControlFlow;

mod body;
mod scope;
use scope::Scope;

pub fn narrowed_ctes(
    query: &Query,
    narrowed: bool,
    outer_order: &[OrderByExpr],
) -> FxHashSet<String> {
    cte_demands(query, narrowed, outer_order).0
}

pub(crate) fn cte_demands(
    query: &Query,
    narrowed: bool,
    outer_order: &[OrderByExpr],
) -> (FxHashSet<String>, FxHashMap<String, Vec<String>>) {
    let Some(with) = query.with.as_ref().filter(|with| !with.recursive) else {
        return Default::default();
    };
    let mut uses = CteUses::default();
    if narrowed {
        uses.query_demands
            .insert(query, Demand::Narrowed.for_query(query));
    }
    uses.record_order(&query.body, outer_order);
    let _ = query.visit_erased(&mut uses);
    let narrowed = uses.resolve();
    let mut conditional = FxHashMap::default();
    for cte in &with.cte_tables {
        let id = uses.scope.definition(&cte.query).id;
        let refs = &uses.uses[id];
        if !refs.whole && !refs.columns.is_empty() && refs.consumers.iter().all(|&c| narrowed[c]) {
            conditional.insert(ident_key(&cte.alias.name), refs.columns.clone());
        }
    }
    (
        with.cte_tables
            .iter()
            .filter(|cte| narrowed[uses.scope.definition(&cte.query).id])
            .map(|cte| ident_key(&cte.alias.name))
            .collect(),
        conditional,
    )
}

#[derive(Clone, Copy)]
enum Demand {
    Whole,
    Narrowed,
    Consumer(usize),
}

#[derive(Default)]
struct Uses {
    columns: Vec<String>,
    referenced: bool,
    whole: bool,
    consumers: Vec<usize>,
}

#[derive(Default)]
struct CteUses {
    scope: Scope,
    uses: Vec<Uses>,
    definition_order: Vec<usize>,
    query_demands: FxHashMap<*const Query, Demand>,
    select_demands: FxHashMap<*const Select, Demand>,
    orders: FxHashMap<*const Select, WholeRowUses>,
    factor_demands: FxHashMap<*const TableFactor, (usize, Demand)>,
}

impl CteUses {
    fn resolve(&self) -> Vec<bool> {
        let mut narrowed = vec![false; self.uses.len()];
        // A nonrecursive reference can only see completed definitions. Visiting in
        // reverse completion order resolves each consumer before its dependencies.
        for &id in self.definition_order.iter().rev() {
            let uses = &self.uses[id];
            narrowed[id] = uses.referenced
                && uses.columns.is_empty()
                && !uses.whole
                && uses.consumers.iter().all(|&consumer| narrowed[consumer]);
        }
        narrowed
    }

    fn record(&mut self, id: usize, demand: Demand) {
        let uses = &mut self.uses[id];
        uses.referenced = true;
        match demand {
            Demand::Whole => uses.whole = true,
            Demand::Narrowed => {}
            Demand::Consumer(consumer) => uses.consumers.push(consumer),
        }
    }
}

impl Visitor for CteUses {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        let demand = self
            .scope
            .enter(query)
            .map(|id| Demand::Consumer(id).for_query(query))
            .or_else(|| self.query_demands.remove(&std::ptr::from_ref(query)))
            .unwrap_or(Demand::Whole);
        self.uses.resize_with(self.scope.len(), Uses::default);
        self.record_order(&query.body, query_order(query));
        self.visit_body(&query.body, demand);
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        self.count_table_arms(&query.body);
        self.definition_order.extend(self.scope.exit(query));
        ControlFlow::Continue(())
    }

    fn pre_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        let select_key = std::ptr::from_ref(select);
        let demand = self
            .select_demands
            .remove(&select_key)
            .unwrap_or(Demand::Whole);
        let order = self.orders.remove(&select_key);
        let mut full = None;
        let mut projected = None;
        visit_unaliased_factors(&select.from, &mut |factor| {
            let Some((id, alias)) = self.scope.reference(factor) else {
                return;
            };
            let narrows = |rows: &WholeRowUses| rows.narrows(factor, Some(&alias));
            if order.as_ref().is_some_and(|order| !narrows(order)) {
                return;
            }
            let demand =
                if narrows(full.get_or_insert_with(|| WholeRowUses::in_select(select, false, &[])))
                {
                    Demand::Narrowed
                } else if !matches!(demand, Demand::Whole)
                    && narrows(
                        projected.get_or_insert_with(|| WholeRowUses::in_select(select, true, &[])),
                    )
                {
                    demand
                } else {
                    Demand::Whole
                };
            let demand = if matches!(demand, Demand::Whole)
                && full
                    .as_ref()
                    .is_some_and(|rows| rows.column_candidate(factor, &alias))
            {
                self.uses[id].columns.push(alias);
                Demand::Narrowed
            } else {
                demand
            };
            self.factor_demands.insert(factor, (id, demand));
        });
        ControlFlow::Continue(())
    }

    fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        if let Some((id, demand)) = self.factor_demands.remove(&std::ptr::from_ref(factor)) {
            self.record(id, demand);
        } else if let Some((id, _)) = self.scope.reference(factor) {
            self.record(id, Demand::Whole);
        }
        ControlFlow::Continue(())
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
