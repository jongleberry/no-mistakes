mod index_names;
pub(super) mod ownership;
mod sequence_names;
use super::alter::partition::prepare_created_index;
use super::resolve;
use crate::schema_state::events::{SqlQualifiedName, SqlSchemaCreateIndex};
use crate::schema_state::model::{SchemaCoverageCategory, SchemaProvenance, SchemaRelationKind};
use crate::schema_state::objects::{SchemaIndex, SchemaIndexKey, SchemaSequence};
use crate::schema_state::SchemaState;
pub(super) use index_names::{
    conditional_drop_index, feasible_index_owners, index_owner, opaque_index,
};
pub(super) use sequence_names::has_uncertain_sequence_names;

pub(super) fn create_index(
    state: &mut SchemaState,
    index: &SqlSchemaCreateIndex,
    provenance: &SchemaProvenance,
) {
    let Some(key) = resolve::relation_key(state, &index.table) else {
        super::guards::record_unresolved_index(state, index, provenance);
        return;
    };
    if index.name.is_none()
        && index
            .keys
            .iter()
            .any(|key| key.column.is_none() && key.inferred_name.is_none())
    {
        resolve::apply_additive_index_opaque(
            state,
            key,
            "unnamed expression index name cannot be inferred statically",
            provenance,
        );
        return;
    }
    let name = if let Some(explicit) = &index.name {
        explicit.name.clone()
    } else if let Some(allocated) = super::names::allocate_index_name(state, &key.0, &key.1, index)
    {
        allocated
    } else {
        resolve::apply_additive_index_opaque(
            state,
            key,
            "unnamed index name may collide with a view dropped by CASCADE",
            provenance,
        );
        return;
    };
    let conditional = index.if_not_exists || index.catalog_guard.is_some();
    if conditional
        && (resolve::schema_name_taken(state, &key.0, &name)
            || super::names::possibly_occupied(state, &key.0, &name))
    {
        if !super::guards::proven_occupied_name(state, &key.0, &name) {
            super::scope::mark_index_change(
                state,
                &index.table,
                index.only,
                "guarded index creation may reuse a name freed by an uncertain migration",
                provenance,
            );
        }
        return;
    }
    let name_uncertain =
        index.name.is_none() && super::names::namespace_is_uncertain(state, &key.0);
    let creation_order = state.allocate_index_order();
    let partitioned = state.relations[&key].kind == SchemaRelationKind::PartitionedTable;
    let (schema_indexes_proven, needs_explicit_validation) =
        index_coverage(state, &key, partitioned && index.only);
    prepare_created_index(state, &key, &name, index.only, needs_explicit_validation);
    let rel = state.relations.get_mut(&key).expect("resolved index owner");
    let keys = index
        .keys
        .iter()
        .map(|key| SchemaIndexKey {
            column: key.column.clone(),
            expression: key.expression.clone(),
            opclass: key.opclass.clone(),
            collation: key.collation.clone(),
            descending: key.descending,
            nulls_first: key.nulls_first,
            ordering_supported: key.column.is_some()
                && key.opclass.is_none()
                && key.collation.is_none()
                && index.access_method.eq_ignore_ascii_case("btree"),
        })
        .collect();
    let propagate = partitioned && !index.only;
    rel.indexes.insert(
        name.clone(),
        SchemaIndex {
            needs_explicit_validation,
            name_uncertain,
            creation_order,
            comment: None,
            comment_provenance: None,
            name: name.clone(),
            access_method: index.access_method.clone(),
            unique: index.unique,
            primary: false,
            constraint_backed: false,
            immediate: true,
            keys,
            include_columns: index.include_columns.clone(),
            predicate: index.predicate.clone(),
            definition: index.ast.to_string(),
            ast: Some(index.ast.clone()),
            partition_of: None,
            proven: (index.name.is_some() && !conditional) || schema_indexes_proven,
            provenance: provenance.clone(),
        },
    );
    if propagate {
        super::alter::partition::propagate_index(state, &key, &name, provenance);
    }
}

fn index_coverage(
    state: &SchemaState,
    owner: &(String, String),
    check_partitions: bool,
) -> (bool, bool) {
    if !check_partitions {
        let indexes_proven = resolve::schema_relations(state, &owner.0)
            .all(|relation| relation.coverage.indexes.is_proven());
        return (indexes_proven, false);
    }
    let cached = state.attachment_coverage.as_ref();
    let find_partitions = cached.is_none();
    let mut has_partitions =
        cached.is_some_and(|coverage| coverage.has_partitions(owner));
    let mut indexes_proven = true;
    for (key, relation) in &state.relations {
        if find_partitions && relation.partition_of.as_ref() == Some(owner) {
            has_partitions = true;
        }
        indexes_proven &= key.0 != owner.0 || relation.coverage.indexes.is_proven();
        if !indexes_proven && (!find_partitions || has_partitions) {
            break;
        }
    }
    (indexes_proven, has_partitions)
}

pub(super) fn drop_index(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    if_exists: bool,
    cascade: bool,
    provenance: &SchemaProvenance,
) {
    let schemas = match &name.schema {
        Some(schema) => vec![schema.clone()],
        None => resolve::effective_search_path(state),
    };
    let (owners, unambiguous) = feasible_index_owners(state, name);
    if !owners.is_empty() && !unambiguous && (name.schema.is_none() || owners.len() > 1) {
        index_names::mark_uncertain_drop(state, owners, cascade, provenance);
        return;
    }
    let dropped_owner = owners.into_iter().next();
    if let Some(owner) = &dropped_owner {
        state
            .relations
            .get_mut(owner)
            .expect("resolved index owner")
            .indexes
            .remove(&name.name);
        let partition_keys = super::alter::drop_partition_indexes(state, owner, &name.name);
        if cascade {
            for (partition, columns) in partition_keys {
                super::alter::drop_referencing_foreign_keys(
                    state, &partition, &columns, provenance,
                );
            }
        }
    }
    if cascade
        && (dropped_owner.is_some()
            || !if_exists
            || state.has_relation_opacity()
            || state.relations.iter().any(|((schema, _), relation)| {
                schemas.contains(schema) && !relation.coverage.indexes.is_proven()
            }))
    {
        super::dependencies::invalidate_referencing_constraints(
            state,
            dropped_owner,
            "DROP INDEX CASCADE may drop dependent foreign keys",
            provenance,
        );
    }
}

pub(super) fn create_sequence(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    if_not_exists: bool,
    temporary: bool,
    owned_by: Option<Option<&[String]>>,
    provenance: &SchemaProvenance,
) {
    let schema = if temporary {
        "pg_temp".to_string()
    } else {
        resolve::creation_schema(state, name.schema.as_deref())
    };
    let resolved_change = owned_by
        .flatten()
        .and_then(|parts| ownership::resolve_owner(state, parts));
    if if_not_exists && resolve::schema_name_taken(state, &schema, &name.name) {
        return;
    }
    state.insert_replayed_sequence(SchemaSequence {
        name_uncertain: false,
        comment: None,
        comment_provenance: None,
        schema,
        name: name.name.clone(),
        owned_by: resolved_change,
        provenance: provenance.clone(),
    });
}
