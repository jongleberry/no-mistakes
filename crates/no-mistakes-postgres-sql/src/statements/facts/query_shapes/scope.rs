use super::relation::Relation;
use crate::statements::{bounds::TemporaryRelations, query_scopes::QueryScopes};
use sqlparser::ast::{OrderBy, Query, Select, SetExpr};

pub(super) struct Scope<'a> {
    temporary: Option<&'a TemporaryRelations>,
    ctes: QueryScopes,
    orders: Vec<Option<QueryOrder>>,
    inputs: Vec<Option<Relation>>,
}

struct QueryOrder {
    clause: usize,
    relation: Relation,
}

impl<'a> Scope<'a> {
    pub(super) fn new(temporary: Option<&'a TemporaryRelations>) -> Self {
        Self {
            temporary,
            ctes: QueryScopes::default(),
            orders: Vec::new(),
            inputs: Vec::new(),
        }
    }

    pub(super) fn enter_query(&mut self, query: &Query) {
        self.ctes.enter(query);
        let order = self.query_order(query);
        self.orders.push(order);
        // A nested query starts with its own input regardless of where it occurs.
        self.inputs.push(None);
    }

    pub(super) fn leave_query(&mut self) {
        self.ctes.exit();
        self.orders.pop();
        self.leave_input();
    }

    pub(super) fn enter_select(&mut self, select: &Select) {
        self.inputs.push(self.relation(select));
    }

    pub(super) fn enter_order(&mut self, order: &OrderBy) {
        if let Some(scope) = self.order_scope(order) {
            self.inputs.push(Some(scope.relation.clone()));
        }
    }

    pub(super) fn leave_order(&mut self, order: &OrderBy) {
        if self.order_scope(order).is_some() {
            self.leave_input();
        }
    }

    pub(super) fn leave_input(&mut self) {
        self.inputs.pop();
    }

    pub(super) fn input(&self) -> Option<&Relation> {
        self.inputs.last()?.as_ref()
    }

    fn relation(&self, select: &Select) -> Option<Relation> {
        Relation::from_select(select, self.ctes.visible(), self.temporary?)
    }

    fn query_order(&mut self, query: &Query) -> Option<QueryOrder> {
        let order = query.order_by.as_ref()?;
        Some(QueryOrder {
            clause: std::ptr::from_ref(order).addr(),
            relation: self.order_input(&query.body)?,
        })
    }

    fn order_input(&mut self, body: &SetExpr) -> Option<Relation> {
        match body {
            SetExpr::Select(select) => self.relation(select),
            SetExpr::Query(query) => {
                self.ctes.enter(query);
                let input = self.order_input(&query.body);
                self.ctes.exit();
                input
            }
            _ => None,
        }
    }

    fn order_scope(&self, order: &OrderBy) -> Option<&QueryOrder> {
        self.orders
            .last()?
            .as_ref()
            .filter(|scope| scope.clause == std::ptr::from_ref(order).addr())
    }
}
