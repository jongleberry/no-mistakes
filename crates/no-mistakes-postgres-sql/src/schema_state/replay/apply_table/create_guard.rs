use super::super::{guards, names, possible_tables};
use super::{resolve, ReplayContext, SchemaCoverageCategory, SchemaProvenance, SchemaState};
use crate::schema_state::{
    objects::PossibleTableReplacement, CatalogGuardBinding, SqlSchemaCreateTable,
};

fn record_same_name_replacement(
    state: &mut SchemaState,
    tx: &mut super::super::columns::TxState,
    key: &(String, String),
    create: &SqlSchemaCreateTable,
    provenance: &SchemaProvenance,
) {
    if !state
        .relations
        .get(key)
        .is_some_and(|relation| relation.possibly_absent)
    {
        return;
    }
    let partition_of = create
        .partition_of
        .as_ref()
        .and_then(|parent| resolve::relation_key(state, parent));
    let inheritance_parent_candidates = create
        .inherits
        .iter()
        .map(|parent| possible_tables::replacement_parent_bindings(state, parent))
        .filter(|parents| parents.may_survive_without_known_parent || !parents.keys.is_empty())
        .collect();
    let replacement = PossibleTableReplacement {
        kind: create.kind,
        unresolved_partition_parent: partition_of
            .is_none()
            .then(|| create.partition_of.clone())
            .flatten(),
        partition_of,
        inheritance_parent_candidates,
        foreign_server: create.foreign_server.clone(),
    };
    let relation = state
        .relations
        .get_mut(key)
        .expect("possibly removed relation");
    // A definite CREATE IF NOT EXISTS establishes the name on every path.
    if !create.conditional
        && create.catalog_guard.is_none()
        && (!create.on_commit_drop || tx.is_active())
    {
        relation.possibly_absent = false;
        state.possibly_removed_tables.remove(key);
        if create.on_commit_drop {
            tx.record_commit_drop(key.clone(), provenance.clone(), true);
        }
    }
    if !relation.possible_replacements.contains(&replacement) {
        relation.possible_replacements.push(replacement);
    }
}

pub(super) fn skip_conditional_create(
    state: &mut SchemaState,
    ctx: &ReplayContext,
    tx: &mut super::super::columns::TxState,
    create: &SqlSchemaCreateTable,
    key: &(String, String),
    provenance: &SchemaProvenance,
) -> bool {
    let schema = key.0.as_str();
    let shadowed_guard = create.catalog_guard == Some(CatalogGuardBinding::SearchPath)
        && (tx.unknown_path || !guards::bare_catalog_is_visible(state, "pg_class"));
    let conditional = create.if_not_exists || create.conditional || create.catalog_guard.is_some();
    let occupied = conditional && resolve::schema_name_taken(state, schema, &key.1);
    let uncertain_occupant = occupied
        && (state.possibly_removed_tables.contains(key)
            || state
                .relations
                .get(key)
                .and_then(|relation| relation.view.as_ref())
                .is_some_and(|view| !view.has_proven_presence())
            || (create.catalog_guard.is_some()
                && !guards::proven_occupied_name(state, schema, &key.1)));
    let typed_replacement = (create.if_not_exists || create.conditional)
        && state
            .relations
            .get(key)
            .is_some_and(|relation| relation.possibly_absent);
    let skipped = occupied && !uncertain_occupant && (create.if_not_exists || !shadowed_guard);
    // A search-path fallback or possibly dropped relation can explain a
    // replay skip without proving that PostgreSQL skipped the query.
    if create.opaque_query
        && (!skipped
            || typed_replacement
            || create.table.schema.is_none()
            || !guards::proven_occupied_name(state, schema, &key.1))
    {
        state.fresh_type_schemas.clear();
    }
    if typed_replacement || skipped {
        record_same_name_replacement(state, tx, key, create, provenance);
        return true;
    }
    if shadowed_guard
        || uncertain_occupant
        || (conditional && names::possibly_occupied(state, schema, &key.1))
    {
        record_uncertain_create(state, tx, create, key, shadowed_guard, provenance);
        return true;
    }
    conditional && ctx.blocks_conditional_create(state, schema, create, provenance)
}

fn record_uncertain_create(
    state: &mut SchemaState,
    tx: &mut super::super::columns::TxState,
    create: &SqlSchemaCreateTable,
    key: &(String, String),
    shadowed_guard: bool,
    provenance: &SchemaProvenance,
) {
    let target = crate::schema_state::SqlQualifiedName {
        schema: Some(key.0.clone()),
        name: key.1.clone(),
    };
    let reason = if shadowed_guard {
        "table existence guard may read a shadowed catalog"
    } else {
        "conditional table creation has more than one possible definition"
    };
    possible_tables::record_create(
        state,
        &target,
        &create.inherits,
        create.partition_of.as_ref(),
        &SchemaCoverageCategory::ALL,
        reason,
        provenance,
    );
    if key.0 == "pg_temp"
        && !create.conditional
        && create.catalog_guard.is_none()
        && create.if_not_exists
        && (!create.on_commit_drop || tx.is_active())
    {
        state.possibly_removed_tables.remove(key);
        if create.on_commit_drop {
            tx.record_commit_drop(key.clone(), provenance.clone(), true);
        }
    }
}
