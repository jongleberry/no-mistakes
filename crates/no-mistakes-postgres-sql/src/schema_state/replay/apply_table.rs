pub(super) use super::columns::build_column;
use super::columns::ReplayContext;
use super::{apply_constraints, resolve};
use crate::schema_state::events::{SqlSchemaConstraintDef, SqlSchemaCreateTable};
use crate::schema_state::model::{RelationCoverage, SchemaCoverageCategory, SchemaProvenance};
use crate::schema_state::{
    objects::{PossibleTableReplacement, SchemaRelation},
    SchemaState,
};
use crate::schema_state::CatalogGuardBinding;
mod additions;
mod copies;
mod drop;
mod empty;
pub(super) use drop::mark_possible_drop;
pub(super) use drop::record_conditional_drop;
mod inherited_constraint_names;
pub(super) use additions::{add_column, add_constraint};
pub(super) use drop::{
    drop_resolved_key, drop_resolved_keys, drop_table, handle_opaque_rename,
    invalidate_dropped_name, invalidate_opaque_presence, is_proven_absent,
    mark_unmodeled_temp_rename, record_rename, record_unresolved_rename, retire_absent_table,
};
pub(super) use empty::empty_relation;

pub(super) fn create_table(
    state: &mut SchemaState,
    ctx: &ReplayContext,
    tx: &mut super::columns::TxState,
    create: &SqlSchemaCreateTable,
    provenance: &SchemaProvenance,
) {
    let schema = if create.temporary {
        "pg_temp".to_string()
    } else {
        resolve::creation_schema(state, create.table.schema.as_deref())
    };
    let key = (schema.clone(), create.table.name.clone());
    if !create.temporary {
        drop::invalidate_created_table(state, &create.table, false);
    }
    if skip_conditional_create(state, ctx, tx.unknown_path, create, &key, provenance) {
        return;
    }
    state.possible_tables.remove(&key);
    state.possible_creation_kinds.remove(&key);
    state.possibly_removed_tables.remove(&key);
    let partition_of = create
        .partition_of
        .as_ref()
        .and_then(|parent| resolve::relation_key(state, parent));
    let inherited_from = create
        .inherits
        .iter()
        .filter_map(|parent| super::possible_tables::inheritance_parent(state, &key, parent, true))
        .collect();
    let mut coverage = RelationCoverage::proven();
    if !create.opaque_categories.is_empty() {
        let reason = create
            .opaque_column_reason
            .as_deref()
            .unwrap_or("table definitions are not statically enumerated");
        for category in &create.opaque_categories {
            coverage.mark_unknown(*category, reason, provenance);
        }
    }
    let mut relation = SchemaRelation {
        foreign_server: create.foreign_server.clone(),
        partition_rename: None,
        temporary: create.temporary,
        unresolved_partition_parent: partition_of
            .is_none()
            .then(|| create.partition_of.clone())
            .flatten(),
        partition_of: partition_of.clone(),
        partition_default: create.partition_default,
        inherited_from,
        partition_key: create.partition_key.as_ref().map(ToString::to_string),
        partition_key_ast: create.partition_key.clone(),
        coverage,
        ..empty_relation((schema, create.table.name.clone()), create.kind, provenance)
    };
    let like_indexes = copies::populate(state, create, &mut relation);
    state.relations.insert(key.clone(), relation);
    for constraint in &create.constraints {
        if !matches!(constraint, SqlSchemaConstraintDef::ForeignKey { .. }) {
            apply_constraints::apply_to_key(state, &key, constraint, provenance);
        }
    }
    if let Some(parent) = &partition_of {
        super::auxiliary::clone_partition_triggers(state, parent, &key);
        super::alter::partition::copy_foreign_keys(state, parent, &key, provenance);
    } else if create.partition_of.is_some() {
        state
            .relations
            .get_mut(&key)
            .expect("new table")
            .coverage
            .mark_unknown(
                SchemaCoverageCategory::Triggers,
                "PARTITION OF parent is not replayed",
                provenance,
            );
    }
    copies::indexes(state, &key, partition_of, like_indexes, provenance);
    for constraint in &create.constraints {
        if matches!(constraint, SqlSchemaConstraintDef::ForeignKey { .. }) {
            apply_constraints::apply_to_key(state, &key, constraint, provenance);
        }
    }
    if create.conditional {
        let relation = state.relations.get_mut(&key).expect("new table");
        let reason = "conditional CREATE TABLE may leave the relation absent";
        relation.mark_possible_removal(reason, provenance);
        for category in SchemaCoverageCategory::ALL
            .into_iter()
            .filter(|category| *category != SchemaCoverageCategory::Partitions)
        {
            relation.mark_unknown(category, reason, provenance);
        }
    }
    inherited_constraint_names::clear_collisions(state.relations.get_mut(&key).expect("new table"));
    if create.on_commit_drop {
        if tx.is_active() {
            tx.record_commit_drop(key, provenance.clone());
        } else {
            drop_resolved_key(state, key, false, provenance);
        }
    } else {
        tx.clear_commit_drop(&key);
    }
}

fn record_same_name_replacement(
    state: &mut SchemaState,
    key: &(String, String),
    create: &SqlSchemaCreateTable,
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
    let replacement = PossibleTableReplacement {
        kind: create.kind,
        unresolved_partition_parent: partition_of
            .is_none()
            .then(|| create.partition_of.clone())
            .flatten(),
        partition_of,
        inherited_from: create
            .inherits
            .iter()
            .filter_map(|parent| resolve::relation_key(state, parent))
            .collect(),
        foreign_server: create.foreign_server.clone(),
    };
    let relation = state
        .relations
        .get_mut(key)
        .expect("possibly removed relation");
    // A definite CREATE IF NOT EXISTS establishes the name on every path.
    if !create.conditional {
        relation.possibly_absent = false;
    }
    if !relation.possible_replacements.contains(&replacement) {
        relation.possible_replacements.push(replacement);
        relation.refresh_replacement_parents();
    }
}

fn skip_conditional_create(
    state: &mut SchemaState,
    ctx: &ReplayContext,
    unknown_path: bool,
    create: &SqlSchemaCreateTable,
    key: &(String, String),
    provenance: &SchemaProvenance,
) -> bool {
    let schema = key.0.as_str();
    let shadowed_guard = create.catalog_guard == Some(CatalogGuardBinding::SearchPath)
        && (unknown_path || !super::guards::bare_catalog_is_visible(state, "pg_class"));
    let conditional = create.if_not_exists || create.conditional || create.catalog_guard.is_some();
    let occupied = conditional && resolve::schema_name_taken(state, schema, &key.1);
    let uncertain_occupant = occupied
        && (state.possibly_removed_tables.contains(key)
            || (create.catalog_guard.is_some()
                && !super::guards::proven_occupied_name(state, schema, &key.1)));
    if occupied && !uncertain_occupant && (create.if_not_exists || !shadowed_guard) {
        record_same_name_replacement(state, key, create);
        return true;
    }
    if shadowed_guard
        || uncertain_occupant
        || (conditional && super::names::possibly_occupied(state, schema, &key.1))
    {
        let target = crate::schema_state::SqlQualifiedName {
            schema: Some(schema.to_owned()),
            name: key.1.clone(),
        };
        let reason = if shadowed_guard {
            "table existence guard may read a shadowed catalog"
        } else {
            "conditional table creation has more than one possible definition"
        };
        super::possible_tables::record_create(
            state,
            &target,
            &create.inherits,
            create.partition_of.as_ref(),
            &SchemaCoverageCategory::ALL,
            reason,
            provenance,
        );
        return true;
    }
    conditional && ctx.blocks_conditional_create(state, schema, create, provenance)
}

pub(super) fn owned_index_keys(
    relation: &SchemaRelation,
) -> impl Iterator<Item = (String, String)> + '_ {
    relation
        .indexes
        .keys()
        .chain(relation.unique_constraints.keys())
        .chain(relation.primary_key.iter().map(|primary| &primary.name))
        .map(|name| (relation.schema.clone(), name.clone()))
}
