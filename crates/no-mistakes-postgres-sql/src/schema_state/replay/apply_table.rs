pub(super) use super::columns::build_column;
use super::columns::ReplayContext;
use super::{apply_constraints, resolve};
use crate::schema_state::events::{SqlSchemaConstraintDef, SqlSchemaCreateTable};
use crate::schema_state::model::{RelationCoverage, SchemaCoverageCategory, SchemaProvenance};
use crate::schema_state::{objects::SchemaRelation, SchemaState};
use std::collections::BTreeMap;
mod additions;
mod copies;
mod drop;
pub(super) use additions::{add_column, add_constraint};
pub(super) use drop::{
    drop_resolved_key, drop_resolved_keys, drop_table, handle_opaque_rename,
    invalidate_dropped_name, invalidate_opaque_presence, is_proven_absent,
    mark_unmodeled_temp_rename, record_rename, record_unresolved_rename,
};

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
        invalidate_opaque_presence(
            state,
            &crate::schema_state::OpaqueTablePresence::CreatedTable(create.table.clone()),
            false,
        );
    }
    if create.if_not_exists
        && (resolve::schema_name_taken(state, &schema, &create.table.name)
            || ctx.blocks_conditional_create(state, &schema, create, provenance))
    {
        record_possible_replacement_parents(state, &key, create);
        return;
    }
    let partition_of = create
        .partition_of
        .as_ref()
        .and_then(|parent| resolve::relation_key(state, parent));
    let inherited_from = create
        .inherits
        .iter()
        .filter_map(|parent| resolve::relation_key(state, parent))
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
        schema,
        name: create.table.name.clone(),
        kind: create.kind,
        foreign_server: create.foreign_server.clone(),
        temporary: create.temporary,
        partition_of: partition_of.clone(),
        partition_default: create.partition_default,
        inherited_from,
        possibly_absent: false,
        possible_replacement_parents: Default::default(),
        partition_key: create.partition_key.as_ref().map(ToString::to_string),
        partition_key_ast: create.partition_key.clone(),
        comment: None,
        comment_provenance: None,
        columns: Vec::new(),
        primary_key: None,
        unique_constraints: BTreeMap::new(),
        foreign_keys: BTreeMap::new(),
        check_constraints: BTreeMap::new(),
        indexes: BTreeMap::new(),
        view: None,
        triggers: BTreeMap::new(),
        policies: BTreeMap::new(),
        row_security_enabled: false,
        row_security_provenance: None,
        row_security_forced: false,
        coverage,
        provenance: provenance.clone(),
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

fn record_possible_replacement_parents(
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
    let parents: Vec<_> = create
        .partition_of
        .iter()
        .chain(&create.inherits)
        .filter_map(|parent| resolve::relation_key(state, parent))
        .collect();
    state
        .relations
        .get_mut(key)
        .expect("possibly removed relation")
        .possible_replacement_parents
        .extend(parents);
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
