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
        self.orders.push(self.query_order(query));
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

    fn query_order(&self, query: &Query) -> Option<QueryOrder> {
        let order = query.order_by.as_ref()?;
        let SetExpr::Select(select) = &*query.body else {
            return None;
        };
        Some(QueryOrder {
            clause: std::ptr::from_ref(order).addr(),
            relation: self.relation(select)?,
        })
    }

    fn order_scope(&self, order: &OrderBy) -> Option<&QueryOrder> {
        self.orders
            .last()?
            .as_ref()
            .filter(|scope| scope.clause == std::ptr::from_ref(order).addr())
    }
}
