use super::{Reads, RelationKey};
use no_mistakes_postgres_sql::idents::ident_key;
use no_mistakes_postgres_sql::usage::qualified_stars;
use sqlparser::ast::{Expr, FunctionArguments, ObjectName, Query, Visitor};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::ControlFlow;

pub(super) struct ColumnReads<'a> {
    pub(super) filter: Option<&'a Expr>,
    pub(super) inside_filter: bool,
    pub(super) owners: Option<&'a BTreeMap<String, RelationKey>>,
    pub(super) sources: BTreeMap<String, (RelationKey, bool)>,
    pub(super) reads: Reads,
    pub(super) bare_rows: BTreeSet<String>,
    pub(super) entered: bool,
}

impl ColumnReads<'_> {
    fn row_argument(&self, name: &ObjectName) -> Option<RelationKey> {
        let (table, qualifier) = name.0.split_last()?;
        let (key, _) = self.sources.get(&ident_key(table.as_ident()?))?;
        match qualifier {
            [] => Some(key.clone()),
            [schema] if ident_key(schema.as_ident()?) == key.0 => Some(key.clone()),
            _ => None,
        }
    }

    fn record_row(&mut self, name: &ObjectName) -> ControlFlow<()> {
        let Some(key) = self.row_argument(name) else {
            return ControlFlow::Break(());
        };
        self.reads.expressions.insert((key, None));
        ControlFlow::Continue(())
    }

    fn resolve(&mut self, expr: &Expr) -> Option<(RelationKey, Option<String>)> {
        match expr {
            Expr::Identifier(ident) => {
                let name = ident_key(ident);
                if self.inside_filter && self.sources.len() == 2 {
                    if let Some(owner) = self.owners.and_then(|owners| owners.get(&name)) {
                        return self
                            .reads
                            .sources
                            .contains(owner)
                            .then(|| (owner.clone(), Some(name)));
                    }
                }
                if let Some((key, true)) = self.sources.get(&name) {
                    self.bare_rows.insert(name);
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

impl Visitor for ColumnReads<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        // A nested SELECT would need its own alias scope.
        if std::mem::replace(&mut self.entered, true) {
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    }

    fn post_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        if self.filter.is_some_and(|filter| std::ptr::eq(filter, expr)) {
            self.inside_filter = false;
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        if self.filter.is_some_and(|filter| std::ptr::eq(filter, expr)) {
            self.inside_filter = true;
        }
        match expr {
            // Parenthesized arguments expose the wildcard as a nested expression.
            Expr::QualifiedWildcard(name, _) => return self.record_row(name),
            Expr::Function(function) => {
                if let FunctionArguments::List(args) = &function.args {
                    for name in qualified_stars(&args.args) {
                        self.record_row(name)?;
                    }
                }
            }
            _ => {}
        }
        // In a two-input USING join, both sources already read every merged
        // key. PostgreSQL may qualify that key when deparsing the projection.
        let merged =
            |this: &Self, name: &String| this.sources.len() == 2 && this.reads.using.contains(name);
        if matches!(expr, Expr::Identifier(ident) if merged(self, &ident_key(ident))) {
            return ControlFlow::Continue(());
        }
        if matches!(expr, Expr::Identifier(_) | Expr::CompoundIdentifier(_)) {
            let Some(read) = self.resolve(expr) else {
                return ControlFlow::Break(());
            };
            if !read.1.as_ref().is_some_and(|name| merged(self, name)) {
                // Projection reads must not mask a dropped or changed filter.
                if self.inside_filter {
                    self.reads.filters.insert(read.clone());
                }
                self.reads.expressions.insert(read);
            }
        }
        ControlFlow::Continue(())
    }
}
