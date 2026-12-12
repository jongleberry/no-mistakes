use super::{Reads, RelationKey};
use no_mistakes_postgres_sql::idents::ident_key;
use sqlparser::ast::{Expr, Query, Visitor};
use std::collections::BTreeMap;
use std::ops::ControlFlow;

pub(super) struct ColumnReads {
    pub(super) sources: BTreeMap<String, (RelationKey, bool)>,
    pub(super) reads: Reads,
    pub(super) entered: bool,
}

impl ColumnReads {
    fn resolve(&self, expr: &Expr) -> Option<(RelationKey, Option<String>)> {
        match expr {
            Expr::Identifier(ident) => {
                let name = ident_key(ident);
                if let Some((key, true)) = self.sources.get(&name) {
                    return Some((key.clone(), None));
                }
                if self.sources.len() != 1 {
                    return None;
                }
                Some((self.sources.values().next()?.0.clone(), Some(name)))
            }
            Expr::CompoundIdentifier(parts) => {
                let (column, qualifier) = parts.split_last()?;
                let (key, _) = self.sources.get(&ident_key(qualifier.last()?))?;
                match qualifier {
                    [_] => {}
                    [schema, _] if ident_key(schema) == key.0 => {}
                    _ => return None,
                }
                Some((key.clone(), Some(ident_key(column))))
            }
            _ => None,
        }
    }
}

impl Visitor for ColumnReads {
    type Break = ();

    fn pre_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        // A nested SELECT would need its own alias scope.
        if std::mem::replace(&mut self.entered, true) {
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        // In a two-input USING join, both sources already read every merged
        // key. PostgreSQL may qualify that key when deparsing the projection.
        let merged = |name: &String| self.sources.len() == 2 && self.reads.using.contains(name);
        if matches!(expr, Expr::Identifier(ident) if merged(&ident_key(ident))) {
            return ControlFlow::Continue(());
        }
        if matches!(expr, Expr::Identifier(_) | Expr::CompoundIdentifier(_)) {
            let Some(read) = self.resolve(expr) else {
                return ControlFlow::Break(());
            };
            if !read.1.as_ref().is_some_and(merged) {
                self.reads.expressions.insert(read);
            }
        }
        ControlFlow::Continue(())
    }
}
