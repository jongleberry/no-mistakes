//! Non-recursive CTE definitions read prior bindings, not their own output names.
use super::{projection_columns, Scan};
use crate::idents::{ident_key, object_name_ident};
use sqlparser::ast::{ObjectName, Query};
use std::ops::ControlFlow;

impl Scan {
    pub(super) fn is_cte(&self, name: &ObjectName) -> bool {
        name.0.len() == 1
            && object_name_ident(name)
                .is_some_and(|ident| self.ctes.contains_key(&ident_key(ident)))
    }
    pub(super) fn finish_frame(&mut self, query: &Query) -> ControlFlow<()> {
        let previous_ctes = self
            .stack
            .last()
            .map(|frame| frame.previous_ctes.clone())
            .unwrap_or_default();
        let result = self.finish_frame_without_query();
        self.ctes = previous_ctes;
        self.complete_cte(query);
        result
    }

    pub(super) fn prepare_ctes(&mut self, query: &Query) {
        if let Some(with) = &query.with {
            for cte in &with.cte_tables {
                let columns = if cte.alias.columns.is_empty() {
                    projection_columns(&cte.query)
                } else {
                    Some(
                        cte.alias
                            .columns
                            .iter()
                            .map(|column| ident_key(&column.name))
                            .collect(),
                    )
                };
                let name = ident_key(&cte.alias.name);
                if with.recursive {
                    self.ctes.insert(name, columns);
                } else {
                    // Identity is local to this borrowed AST traversal; it never affects output order.
                    self.pending_ctes.insert(
                        std::ptr::from_ref::<Query>(cte.query.as_ref()) as usize,
                        (name, columns),
                    );
                }
            }
        }
    }

    pub(super) fn complete_cte(&mut self, query: &Query) {
        if let Some((name, columns)) = self
            .pending_ctes
            .remove(&(std::ptr::from_ref::<Query>(query) as usize))
        {
            self.ctes.insert(name, columns);
        }
    }
}
