use super::{InventoryLockFact, Segments};
use sqlparser::ast::{Query, Statement, Visitor};
use sqlparser::tokenizer::Span;
use std::ops::ControlFlow;

pub(super) struct Scan<'a, 'sql> {
    pub(super) primary: &'a Segments<'sql>,
    pub(super) fallback: Option<&'a Segments<'sql>>,
    pub(super) inventory: &'a mut Vec<InventoryLockFact>,
    pub(super) scope: Option<Span>,
}

impl Visitor for Scan<'_, '_> {
    type Break = ();

    fn pre_visit_statement(&mut self, statement: &Statement) -> ControlFlow<()> {
        if let Statement::Lock(lock) = statement {
            if self
                .primary
                .table_lock(lock, self.scope.is_some(), self.inventory)
                .is_none()
            {
                if let Some(fallback) = self.fallback {
                    fallback.table_lock(lock, self.scope.is_some(), self.inventory);
                }
            }
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        if !query.locks.is_empty() && !self.primary.row_locks(query, self.scope, self.inventory) {
            if let Some(fallback) = self.fallback {
                fallback.row_locks(query, self.scope, self.inventory);
            }
        }
        ControlFlow::Continue(())
    }
}
