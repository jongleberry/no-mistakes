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
    let (expected, authored_rows) = reads(authored, schema, bindings, true)?;
    let (actual, observed_rows) = reads(observed, schema, bindings, false)?;
    // The usage visitor also counts bare row names as scalar columns.
    // Explicit relation.* arguments never need that correction.
    let mut columns = authored_columns.clone();
    for name in authored_rows {
        columns.remove(&name);
    }
    for name in observed_rows {
        if actual.using.contains(&name)
            || actual
                .sources
                .iter()
                .any(|source| shadows(snapshot, source, &name))
        {
            return None;
        }
        observed_columns.remove(&name);
    }
    Some(expected == actual && columns == *observed_columns)
}

// A column name alone cannot distinguish i.id = s.id from i.id = i.id.
// Keep whole rows distinct from scalar columns, even for the same spelling.
#[derive(Default, PartialEq, Eq)]
struct Reads {
    expressions: BTreeSet<(RelationKey, Option<String>)>,
    filters: BTreeSet<(RelationKey, Option<String>)>,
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

fn reads(
    query: &Query,
    schema: &str,
    bindings: &Bindings<'_>,
    authored: bool,
) -> Option<(Reads, BTreeSet<String>)> {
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
        bare_rows: BTreeSet::new(),
        entered: false,
        filter: select.selection.as_ref(),
        inside_filter: false,
    };
    query
        .visit_erased(&mut visitor)
        .is_continue()
        .then_some((visitor.reads, visitor.bare_rows))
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
    let row = if authored || alias.is_some() || bindings.renames.is_empty() {
        bindings
            .qualifiers
            .is_some_and(|names| names.contains(&qualifier))
    } else {
        bindings.row_sources.contains(&key)
    };
    Some((qualifier, key, row))
}

// Normalize only proven scalar references in WHERE. The general usage visitor
// must still see genuine whole-row reads elsewhere in the query.
pub(super) fn qualify_filter(
    view: &super::SchemaView,
    authored: &mut no_mistakes_postgres_sql::schema_state::ViewQueryEvidence,
    schema: &str,
    bindings: &Bindings<'_>,
) -> Option<()> {
    use no_mistakes_postgres_sql::erased_visit_fn::visit_expressions_mut;
    use sqlparser::ast::{Expr, Ident};
    use std::ops::ControlFlow;
    if view.natural_filter_owners.is_empty() {
        return Some(());
    }
    let SetExpr::Select(select) = authored.query.body.as_mut() else {
        return None;
    };
    let from = select.from.first()?;
    let mut qualifiers = BTreeMap::new();
    for factor in std::iter::once(&from.relation).chain(from.joins.iter().map(|j| &j.relation)) {
        let (alias, key, _) = source(factor, schema, bindings, false)?;
        qualifiers.insert(key, Ident::with_quote('"', alias));
    }
    let mut changed = false;
    let _: ControlFlow<()> = visit_expressions_mut(select.selection.as_mut()?, |expr| {
        if let Expr::Identifier(column) = expr {
            if let Some(alias) = view
                .natural_filter_owners
                .get(&ident_key(column))
                .and_then(|owner| qualifiers.get(owner))
            {
                *expr = Expr::CompoundIdentifier(vec![alias.clone(), column.clone()]);
                changed = true;
            }
        }
        ControlFlow::Continue(())
    });
    if changed {
        authored.usage = super::SqlCatalogUsage::default();
        let _ = authored.query.visit_erased(&mut authored.usage);
    }
    Some(())
}
