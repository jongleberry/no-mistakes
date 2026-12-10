use super::{resolve, BTreeMap, BTreeSet, RelationKey, SchemaState, SqlQualifiedName};
use crate::erased_visit_mut::VisitMutErased;
use crate::idents::ident_key;
use crate::schema_state::replay::alter::expressions::pg_ident;
use sqlparser::ast::{Query, SetExpr, TableFactor, VisitorMut};
use std::{borrow::Cow, ops::ControlFlow};

type SourceBindings<'a> = Vec<(&'a SqlQualifiedName, RelationKey)>;

pub(super) fn resolve_sources<'a>(
    state: &SchemaState,
    relations: &'a [SqlQualifiedName],
) -> (SourceBindings<'a>, BTreeSet<SqlQualifiedName>) {
    let mut bound = Vec::new();
    let mut unresolved = BTreeSet::new();
    for name in relations {
        if let Some(key) = resolve::relation_key(state, name) {
            bound.push((name, key));
        } else {
            unresolved.insert(name.clone());
        }
    }
    (bound, unresolved)
}

pub(super) fn unresolved_source_schemas(
    state: &SchemaState,
    unresolved: &BTreeSet<SqlQualifiedName>,
    known_path: bool,
) -> Option<BTreeSet<String>> {
    if !known_path
        || !unresolved.iter().any(|source| source.schema.is_none())
        || state.search_path.iter().any(|schema| schema == "$user")
    {
        return None;
    }
    // PostgreSQL searches its catalog even when the path omits it.
    let mut schemas: BTreeSet<_> = resolve::effective_search_path(state).into_iter().collect();
    schemas.insert("pg_catalog".into());
    Some(schemas)
}

pub(super) fn qualify<'a>(
    query: &'a Query,
    bindings: &[(&SqlQualifiedName, RelationKey)],
) -> Option<Cow<'a, Query>> {
    let unqualified = bindings
        .iter()
        .filter(|(name, _)| name.schema.is_none())
        .map(|(name, key)| (name.name.as_str(), key));
    let mut visitor = Qualification {
        unqualified: unqualified.collect(),
    };
    if visitor.unqualified.is_empty() {
        return Some(Cow::Borrowed(query));
    }
    let mut query = query.clone();
    if let SetExpr::Table(table) = query.body.as_mut() {
        if table.schema_name.is_none() && query.with.is_none() {
            let name = ident_key(table.table_name.as_ref()?);
            let (schema, _) = visitor.unqualified.get(name.as_str())?;
            table.schema_name = Some(pg_ident(schema));
        }
    }
    query
        .visit_mut_erased(&mut visitor)
        .is_continue()
        .then_some(Cow::Owned(query))
}

struct Qualification<'a> {
    unqualified: BTreeMap<&'a str, &'a RelationKey>,
}

impl VisitorMut for Qualification<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, query: &mut Query) -> ControlFlow<()> {
        let cte_shadows_binding = query
            .with
            .iter()
            .flat_map(|with| &with.cte_tables)
            .any(|cte| {
                self.unqualified
                    .contains_key(ident_key(&cte.alias.name).as_str())
            });
        if cte_shadows_binding || has_unqualified_table_arm(&query.body) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }

    fn pre_visit_table_factor(&mut self, table: &mut TableFactor) -> ControlFlow<()> {
        if let TableFactor::Table {
            name, args: None, ..
        } = table
        {
            if let [part] = name.0.as_slice() {
                if let Some((schema, relation)) = part
                    .as_ident()
                    .and_then(|ident| self.unqualified.get(ident_key(ident).as_str()).copied())
                {
                    *name = super::super::relations::object_name(schema, relation);
                }
            }
        }
        ControlFlow::Continue(())
    }
}

fn has_unqualified_table_arm(body: &SetExpr) -> bool {
    match body {
        SetExpr::Table(table) => table.schema_name.is_none(),
        SetExpr::SetOperation { left, right, .. } => {
            has_unqualified_table_arm(left) || has_unqualified_table_arm(right)
        }
        _ => false,
    }
}
pub(super) fn record_possible_destination(
    state: &mut crate::schema_state::SchemaState,
    source: &(String, String),
    destination: (String, String),
    kind: crate::schema_state::SchemaRelationKind,
) {
    if let Some(view) = state
        .relations
        .get_mut(source)
        .and_then(|relation| relation.view.as_mut())
    {
        view.possibly_removed = true;
    }
    super::super::super::apply_table::invalidate_dropped_name(
        state,
        Some(&destination.0),
        &destination.1,
    );
    state.record_possible_creation_kind(destination.clone(), kind);
    state.possible_tables.entry(destination).or_default();
}
