//! Which tables an unmodeled statement can give other generated columns.
use super::{drop_descendant_closure, relation_key};
use crate::schema_state::events::{OpaqueTablePresence, SqlQualifiedName};
use crate::schema_state::{SchemaProvenance, SchemaState};
use crate::types::{SqlUnanalyzableStatement, SqlUnreadColumnScope};
use std::collections::BTreeSet;

type RelationKey = (String, String);

/// `None` when the statement may have changed any table.
pub(super) fn changed_by_unread(
    state: &SchemaState,
    stmt: &SqlUnanalyzableStatement,
    search_path_unknown: bool,
) -> Option<BTreeSet<RelationKey>> {
    match &stmt.column_scope {
        SqlUnreadColumnScope::AnyTable => None,
        SqlUnreadColumnScope::NoTable | SqlUnreadColumnScope::Nothing => Some(BTreeSet::new()),
        SqlUnreadColumnScope::Table(None, _) if search_path_unknown => None,
        SqlUnreadColumnScope::Table(schema, name) => {
            let table = SqlQualifiedName {
                schema: schema.clone(),
                name: name.clone(),
            };
            Some(with_descendants(state, vec![relation_key(state, &table)?]))
        }
    }
}

/// `None` when the statement may have changed any table.
pub(in crate::schema_state::replay) fn changed_by_opaque(
    state: &SchemaState,
    presence: &OpaqueTablePresence,
) -> Option<BTreeSet<RelationKey>> {
    let OpaqueTablePresence::DroppedSchemas(schemas) = presence else {
        return None;
    };
    let dropped = state
        .relations
        .keys()
        .filter(|(schema, _)| schemas.contains(schema))
        .cloned()
        .collect();
    Some(with_descendants(state, dropped))
}

fn with_descendants(state: &SchemaState, roots: Vec<RelationKey>) -> BTreeSet<RelationKey> {
    let tables = drop_descendant_closure(state, roots, true);
    tables.dropped.into_iter().chain(tables.uncertain).collect()
}

/// Replay leaves out a generated column when an earlier gap hides whether it exists.
pub(in crate::schema_state::replay) fn lose_generated_columns(
    state: &mut SchemaState,
    table: &RelationKey,
    at: &SchemaProvenance,
) {
    for key in with_descendants(state, vec![table.clone()]) {
        if let Some(relation) = state.relations.get_mut(&key) {
            relation.coverage.lose_generated_columns(at);
        }
    }
}
