use super::{Bindings, RelationKey, Snapshot};
use crate::catalog::from_state::format_relation_key;
use no_mistakes_postgres_sql::usage::join_reads;
use no_mistakes_postgres_sql::{erased_visit::VisitErased, idents::ident_key};
use sqlparser::ast::{Query, SetExpr, TableFactor};
use std::collections::{BTreeMap, BTreeSet};
mod columns;
use columns::ColumnReads;

pub(super) fn matching_reads(
    authored: &Query,
    observed: &Query,
    schema: &str,
    bindings: &Bindings<'_>,
    authored_columns: &BTreeSet<String>,
    observed_columns: &mut BTreeSet<String>,
    snapshot: &Snapshot,
) -> Option<bool> {
    let expected = reads(authored, schema, bindings, true)?;
    let actual = reads(observed, schema, bindings, false)?;
    // USING columns and other non-expression reads still need the usage check.
    // Only a verified whole-row reference may change its spelling.
    let mut columns = authored_columns.clone();
    for (old, new) in &bindings.renames {
        if expected.expressions.contains(&(new.clone(), None)) {
            if actual.using.contains(&new.1)
                || actual
                    .sources
                    .iter()
                    .any(|source| shadows(snapshot, source, &new.1))
            {
                return None;
            }
            columns.remove(&old.1);
            observed_columns.remove(&new.1);
        }
    }
    Some(expected == actual && columns == *observed_columns)
}

// A column name alone cannot distinguish i.id = s.id from i.id = i.id.
// Keep whole rows distinct from scalar columns, even for the same spelling.
#[derive(Default, PartialEq, Eq)]
struct Reads {
    expressions: BTreeSet<(RelationKey, Option<String>)>,
    using: BTreeSet<String>,
    sources: BTreeSet<RelationKey>,
}

fn shadows(snapshot: &Snapshot, (schema, name): &RelationKey, column: &str) -> bool {
    if snapshot
        .schema
        .as_ref()
        .is_some_and(|scope| scope != schema)
    {
        return false;
    }
    let key = format_relation_key(schema, name, snapshot.schema.as_deref());
    snapshot
        .tables
        .get(&key)
        .and_then(|table| table.columns.as_ref())
        .is_some_and(|columns| columns.contains_key(column))
        || snapshot
            .views
            .get(&key)
            .and_then(|view| view.columns.as_ref())
            .is_some_and(|columns| columns.contains_key(column))
}

fn reads(query: &Query, schema: &str, bindings: &Bindings<'_>, authored: bool) -> Option<Reads> {
    let SetExpr::Select(select) = query.body.as_ref() else {
        return None;
    };
    let mut sources = BTreeMap::new();
    let mut evidence = Reads::default();
    for from in &select.from {
        join_reads(from, &mut evidence.using);
        for factor in std::iter::once(&from.relation).chain(from.joins.iter().map(|j| &j.relation))
        {
            let (qualifier, key, row) = source(factor, schema, bindings, authored)?;
            evidence.sources.insert(key.clone());
            if sources.insert(qualifier, (key, row)).is_some() {
                return None;
            }
        }
    }
    let mut visitor = ColumnReads {
        sources,
        reads: evidence,
        entered: false,
    };
    query
        .visit_erased(&mut visitor)
        .is_continue()
        .then_some(visitor.reads)
}

fn source(
    factor: &TableFactor,
    schema: &str,
    bindings: &Bindings<'_>,
    authored: bool,
) -> Option<(String, RelationKey, bool)> {
    let TableFactor::Table {
        name,
        alias,
        args: None,
        ..
    } = factor
    else {
        return None;
    };
    if alias.as_ref().is_some_and(|a| !a.columns.is_empty()) {
        return None;
    }
    let (owner, table) = match name.0.as_slice() {
        [table] => (None, ident_key(table.as_ident()?)),
        [owner, table] => (
            Some(ident_key(owner.as_ident()?)),
            ident_key(table.as_ident()?),
        ),
        _ => return None,
    };
    let qualifier = alias
        .as_ref()
        .map_or_else(|| table.clone(), |a| ident_key(&a.name));
    let default = bindings
        .schemas
        .get(table.as_str())
        .copied()
        .unwrap_or(schema);
    let mut key = (owner.unwrap_or_else(|| default.to_owned()), table);
    if authored {
        key = bindings.renames.get(&key).cloned().unwrap_or(key);
    }
    let row = alias.is_none() && bindings.row_sources.contains(&key);
    Some((qualifier, key, row))
}
