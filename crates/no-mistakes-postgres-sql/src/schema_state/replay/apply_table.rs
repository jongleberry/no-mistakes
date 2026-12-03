use super::{apply_constraints, columns::build_column, resolve};
use crate::schema_state::events::{SqlQualifiedName, SqlSchemaConstraintDef, SqlSchemaCreateTable};
use crate::schema_state::model::{
    RelationCoverage, SchemaCoverageCategory, SchemaProvenance, SchemaRelationKind,
};
use crate::schema_state::objects::SchemaRelation;
use crate::schema_state::SchemaState;
use std::collections::{BTreeMap, BTreeSet};

mod additions;
mod copies;
pub(super) use additions::{add_column, add_constraint};

pub(super) fn create_table(
    state: &mut SchemaState,
    create: &SqlSchemaCreateTable,
    provenance: &SchemaProvenance,
) {
    let schema = if create.temporary {
        "pg_temp".to_string()
    } else {
        resolve::creation_schema(state, create.table.schema.as_deref())
    };
    let key = (schema.clone(), create.table.name.clone());
    if create.if_not_exists && resolve::schema_name_taken(state, &schema, &create.table.name) {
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
        kind: if create.partitioned {
            SchemaRelationKind::PartitionedTable
        } else {
            SchemaRelationKind::Table
        },
        temporary: create.temporary,
        partition_of: partition_of.clone(),
        partition_default: create.partition_default,
        inherited_from,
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
}

pub(super) fn drop_table(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    if_exists: bool,
    cascade: bool,
    provenance: &SchemaProvenance,
) {
    let Some(key) = resolve::relation_key(state, table) else {
        if cascade && (!if_exists || !state.opaque_statements.is_empty()) {
            resolve::apply_opaque(
                state,
                None,
                &SchemaCoverageCategory::ALL,
                "DROP TABLE CASCADE on unknown target",
                provenance,
            );
            super::auxiliary::invalidate_view_candidates(state, table, provenance);
        }
        return;
    };
    if let Some(parent) = state.relations[&key].partition_of.clone() {
        super::alter::partition::retain_incomplete_parent_coverage(state, &parent, provenance);
    }
    // Partitions have an automatic dependency on the parent and are always dropped.
    // Inheritance children are dropped only with CASCADE.
    let dropped = resolve::descendant_closure(state, key, cascade);
    let indexes: Vec<_> = if cascade {
        dropped
            .iter()
            .flat_map(|key| owned_index_keys(&state.relations[key]))
            .collect()
    } else {
        Vec::new()
    };
    for rel_key in &dropped {
        state.relations.remove(rel_key);
    }
    let sequences = super::dependencies::remove_owned_sequences(state, &dropped);
    if cascade {
        let roots: Vec<_> = dropped
            .iter()
            .cloned()
            .chain(sequences)
            .chain(indexes)
            .collect();
        super::auxiliary::cascade_relation_dependents(state, &roots, provenance);
        for rel in state.relations.values_mut() {
            rel.foreign_keys.retain(|_, fk| {
                !dropped
                    .iter()
                    .any(|(ds, dt)| ds == &fk.referenced_schema && dt == &fk.referenced_table)
            });
        }
    } else {
        let dropped: BTreeSet<_> = dropped.iter().collect();
        for rel in state.relations.values_mut() {
            rel.triggers.retain(|_, trigger| {
                trigger
                    .referenced_table
                    .as_ref()
                    .is_none_or(|key| !dropped.contains(key))
            });
        }
    }
}

fn owned_index_keys(relation: &SchemaRelation) -> impl Iterator<Item = (String, String)> + '_ {
    relation
        .indexes
        .keys()
        .chain(relation.unique_constraints.keys())
        .chain(relation.primary_key.iter().map(|primary| &primary.name))
        .map(|name| (relation.schema.clone(), name.clone()))
}
