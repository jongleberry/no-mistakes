use no_mistakes_postgres_sql::idents::ident_key;
use sqlparser::ast::{Expr, VisitorMut};
use std::collections::BTreeMap;
use std::ops::ControlFlow;

pub(super) struct Substitute<'a> {
    pub(super) qualifier: &'a str,
    pub(super) columns: &'a BTreeMap<String, Vec<Expr>>,
    pub(super) row_idx: usize,
}

impl VisitorMut for Substitute<'_> {
    type Break = ();

    fn pre_visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<()> {
        let replacement = match expr {
            Expr::Identifier(id) => self
                .columns
                .get(&ident_key(id))
                .map(|rows| rows[self.row_idx].clone()),
            Expr::CompoundIdentifier(parts) => match parts.as_slice() {
                [q, col] if ident_key(q) == self.qualifier => self
                    .columns
                    .get(&ident_key(col))
                    .map(|rows| rows[self.row_idx].clone()),
                _ => return ControlFlow::Break(()),
            },
            _ => return ControlFlow::Continue(()),
        };
        if let Some(value) = replacement {
            *expr = value;
            ControlFlow::Continue(())
        } else {
            ControlFlow::Break(())
        }
    }
}
