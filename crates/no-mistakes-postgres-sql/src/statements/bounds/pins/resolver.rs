mod canonical;
mod outputs;
mod sources;
use super::super::super::value::{is_placeholder_ident_at, PlaceholderPositions};
use super::correlated::{reads_outer_rows, Reads};
use crate::idents::{ident_key, unwrap_expr};
use crate::sql_names::decoded_parts;
use crate::statements::{
    SqlBareRead, SqlBoundItem, SqlBoundItemKind, SqlPinSource, SqlQualifiedRead,
};
use outputs::caller_outputs;
use sqlparser::ast::{Expr, Query};
use std::collections::{BTreeMap, BTreeSet};

/// Maps column references to FROM items by alias, or by table name when unaliased.
pub(in super::super) struct Resolver {
    pub(in super::super) visible: std::ops::Range<usize>,
    join_aliases: BTreeSet<String>,
    joined_output: Option<String>,
    names: Vec<(Option<String>, Vec<String>)>,
    /// Only base relations take pins; a derived item is sized by its own query.
    tables: Vec<bool>,
    /// Independently caller-sized projected values, keyed by the item's visible column names.
    caller_outputs: Vec<BTreeSet<String>>,
    array_outputs: Vec<BTreeMap<String, crate::SqlBoundQuery>>,
    /// What each item answers to (its alias, else its table name): the qualifiers a subquery
    /// would use to read the row being checked.
    outer: BTreeSet<Vec<String>>,
    /// The CTE names in scope: a one-part table name that is one is not a base table.
    ctes: BTreeMap<String, Option<BTreeSet<String>>>,
    positions: Option<Vec<(u32, u32)>>,
}

/// What a pin's value is sized by, and the bare columns its subqueries read.
#[derive(Clone)]
pub(super) struct Sourced {
    pub(super) source: SqlPinSource,
    pub(super) reads: Vec<SqlBareRead>,
    pub(super) qualified_reads: Vec<SqlQualifiedRead>,
}

impl Resolver {
    pub(in super::super) fn new(
        items: &[SqlBoundItem],
        ctes: BTreeMap<String, Option<BTreeSet<String>>>,
        positions: PlaceholderPositions<'_>,
    ) -> Self {
        let names: Vec<_> = items
            .iter()
            .map(|item| {
                // An explicit alias hides even a matching schema-qualified table name.
                let full = match &item.kind {
                    SqlBoundItemKind::Table(name) if !item.alias_explicit => decoded_parts(name),
                    _ => Vec::new(),
                };
                let short = item.alias.clone().or_else(|| full.last().cloned());
                (short, full)
            })
            .collect();
        let tables = items
            .iter()
            .map(|item| matches!(item.kind, SqlBoundItemKind::Table(_)))
            .collect();
        let mut outer = BTreeSet::new();
        for (short, full) in &names {
            if let Some(name) = short {
                outer.insert(vec![name.clone()]);
            }
            if full.len() > 1 {
                outer.insert(full.clone());
            }
        }
        Self {
            visible: 0..items.len(),
            join_aliases: BTreeSet::new(),
            joined_output: None,
            caller_outputs: items.iter().map(caller_outputs).collect(),
            array_outputs: items.iter().map(outputs::array_outputs).collect(),
            names,
            tables,
            outer,
            ctes,
            positions: positions.map(<[(u32, u32)]>::to_vec),
        }
    }

    pub(in super::super) fn is_table(&self, item: usize) -> bool {
        self.tables[item]
    }

    /// What `query` reads of these items, so how far it depends on the row checked.
    pub(in super::super) fn reads(&self, query: &Query) -> Reads {
        reads_outer_rows(query, &self.outer, &self.ctes, self.positions.as_deref())
    }

    pub(in super::super) fn reads_with_outer(
        &self,
        query: &Query,
        enclosing: &BTreeSet<Vec<String>>,
    ) -> Reads {
        let mut outer = self.outer.clone();
        outer.extend(enclosing.iter().cloned());
        reads_outer_rows(query, &outer, &self.ctes, self.positions.as_deref())
    }

    /// The item and column when `expr` is a bare column of one FROM item.
    pub(in super::super) fn column(&self, expr: &Expr) -> Option<(usize, String)> {
        match unwrap_expr(expr) {
            // A recovered `${…}` interpolation is a bind, never a column.
            Expr::Identifier(ident)
                if is_placeholder_ident_at(ident, self.positions.as_deref()) =>
            {
                None
            }
            Expr::Identifier(ident) => (self.names.len() == 1).then(|| (0, ident_key(ident))),
            Expr::CompoundIdentifier(parts) => {
                let (column, prefix) = parts.split_last()?;
                let qualifier: Vec<_> = prefix.iter().map(ident_key).collect();
                Some((self.item_named(&qualifier)?, ident_key(column)))
            }
            _ => None,
        }
    }

    pub(in super::super) fn join_output(
        &mut self,
        members: &std::ops::Range<usize>,
        alias: &str,
        plain: bool,
    ) {
        // Only a sole joined table has exactly the same owner set as a bare column.
        self.joined_output = (plain && *members == (0..self.names.len())).then(|| alias.to_owned());
    }

    pub(super) fn candidate_column(&self, expr: &Expr) -> Option<String> {
        match unwrap_expr(expr) {
            Expr::CompoundIdentifier(parts) => match parts.as_slice() {
                [alias, column] if self.joined_output.as_ref() == Some(&ident_key(alias)) => {
                    Some(ident_key(column))
                }
                _ => None,
            },
            Expr::Identifier(ident)
                if self.names.len() > 1
                    && !is_placeholder_ident_at(ident, self.positions.as_deref()) =>
            {
                Some(ident_key(ident))
            }
            _ => None,
        }
    }

    pub(super) fn projected_array(&self, expr: &Expr) -> Option<Sourced> {
        let (item, column) = self.column(expr)?;
        Some(Sourced {
            source: SqlPinSource::ArrayQuery(self.array_outputs[item].get(&column)?.clone()),
            reads: Vec::new(),
            qualified_reads: Vec::new(),
        })
    }

    /// A join alias hides its members after their own ON clauses have been bound.
    pub(in super::super) fn hide(&mut self, members: std::ops::Range<usize>, alias: &str) {
        self.join_aliases.insert(alias.to_owned());
        self.outer.insert(vec![alias.to_owned()]);
        self.names[members].fill_with(Default::default);
    }

    fn item_named(&self, qualifier: &[String]) -> Option<usize> {
        let mut matches = self
            .names
            .iter()
            .enumerate()
            .filter(|(i, _)| self.visible.contains(i))
            .filter(|(_, (short, full))| match qualifier {
                [name] => !self.join_aliases.contains(name) && short.as_ref() == Some(name),
                _ => !full.is_empty() && full == qualifier,
            });
        let (item, _) = matches.next()?;
        matches.next().is_none().then_some(item)
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
