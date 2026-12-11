use super::{CteUses, Demand};
use crate::erased_visit::VisitErased;
use crate::idents::ident_key;
use crate::star_projection::keeps_narrowing;
use sqlparser::ast::{OrderByExpr, SetExpr};

impl CteUses {
    pub(super) fn record_order(&mut self, body: &SetExpr, order: &[OrderByExpr]) {
        if !order.is_empty() {
            let mut body = body;
            while let SetExpr::Query(query) = body {
                body = &query.body;
            }
            if let SetExpr::Select(select) = body {
                let rows = self.orders.entry(select.as_ref()).or_default();
                for expression in order {
                    let _ = expression.visit_erased(rows);
                }
            }
        }
    }

    pub(super) fn visit_body(&mut self, body: &SetExpr, demand: Demand) {
        match body {
            SetExpr::Select(select) => {
                self.select_demands.insert(select.as_ref(), demand);
            }
            SetExpr::Query(query) => {
                self.query_demands.insert(query.as_ref(), demand);
            }
            SetExpr::SetOperation {
                op,
                set_quantifier,
                left,
                right,
            } => {
                let demand = if keeps_narrowing(op, set_quantifier) {
                    demand
                } else {
                    Demand::Whole
                };
                self.visit_body(left, demand);
                self.visit_body(right, demand);
            }
            _ => {}
        }
    }
    pub(super) fn count_table_arms(&mut self, body: &SetExpr) {
        match body {
            SetExpr::Table(table) if table.schema_name.is_none() => {
                if let Some(id) = table
                    .table_name
                    .as_ref()
                    .and_then(|name| self.scope.lookup(&ident_key(name)))
                {
                    self.record(id, Demand::Whole);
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
