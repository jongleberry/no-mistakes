mod index_names;
pub(super) mod ownership;
use super::resolve;
use crate::schema_state::events::{SqlQualifiedName, SqlSchemaCreateIndex};
use crate::schema_state::model::{SchemaCoverageCategory, SchemaProvenance, SchemaRelationKind};
use crate::schema_state::objects::{SchemaIndex, SchemaIndexKey, SchemaSequence};
use crate::schema_state::SchemaState;
pub(super) use index_names::{index_owner, opaque_index};
use ownership::resolve_owner;
use std::collections::BTreeSet;

pub(super) fn create_index(
    state: &mut SchemaState,
    index: &SqlSchemaCreateIndex,
    provenance: &SchemaProvenance,
) {
    let Some(key) = resolve::relation_key(state, &index.table) else {
        return;
    };
    if index.name.is_none()
        && index
            .keys
            .iter()
            .any(|key| key.column.is_none() && key.inferred_name.is_none())
    {
        resolve::apply_opaque(
            state,
            Some(&index.table),
            &[SchemaCoverageCategory::Indexes],
            "unnamed expression index name cannot be inferred statically",
            provenance,
        );
        return;
    }
    let name = index
        .name
        .as_ref()
        .map(|n| n.name.clone())
        .unwrap_or_else(|| {
            let columns = default_index_columns(index);
            super::names::allocate_schema_name(state, &key.0, &key.1, Some(&columns), "idx")
        });
    if index.if_not_exists && resolve::schema_name_taken(state, &key.0, &name) {
        return;
    }
    let creation_order = state.allocate_index_order();
    let Some(rel) = state.relations.get_mut(&key) else {
        return;
    };
    let keys = index
        .keys
        .iter()
        .map(|key| SchemaIndexKey {
            column: key.column.clone(),
            expression: key.expression.clone(),
            opclass: key.opclass.clone(),
            descending: key.descending,
            nulls_first: key.nulls_first,
            ordering_supported: key.column.is_some()
                && key.opclass.is_none()
                && index.access_method.eq_ignore_ascii_case("btree"),
        })
        .collect();
    let propagate = rel.kind == SchemaRelationKind::PartitionedTable && !index.only;
    rel.indexes.insert(
        name.clone(),
        SchemaIndex {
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
            provenance: provenance.clone(),
        },
    );
    if propagate {
        super::alter::partition::propagate_index(state, &key, &name, provenance);
    }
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
    let dropped_owner = index_owner(state, name);
    if let Some(relation) = dropped_owner
        .as_ref()
        .and_then(|owner| state.relations.get_mut(owner))
    {
        relation.indexes.remove(&name.name);
        if let Some(owner) = &dropped_owner {
            let partition_keys = super::alter::drop_partition_indexes(state, owner, &name.name);
            if cascade {
                for (partition, columns) in partition_keys {
                    super::alter::drop_referencing_foreign_keys(
                        state, &partition, &columns, provenance,
                    );
                }
            }
        }
    }
    if cascade
        && (dropped_owner.is_some()
            || !if_exists
            || !state.opaque_statements.is_empty()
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
    let key = (schema.clone(), name.name.clone());
    let resolved_change = owned_by
        .flatten()
        .and_then(|parts| resolve_owner(state, parts));
    if if_not_exists && resolve::schema_name_taken(state, &schema, &name.name) {
        return;
    }
    state.sequences.insert(
        key,
        SchemaSequence {
            comment: None,
            comment_provenance: None,
            schema,
            name: name.name.clone(),
            owned_by: resolved_change,
            provenance: provenance.clone(),
        },
    );
}

fn default_index_columns(index: &SqlSchemaCreateIndex) -> String {
    let mut occupied = BTreeSet::new();
    let parts: Vec<_> = index
        .keys
        .iter()
        .filter_map(|key| key.column.as_deref().or(key.inferred_name.as_deref()))
        .chain(index.include_columns.iter().map(String::as_str))
        .map(|base| {
            let name = resolve::allocate_name(base, |candidate| occupied.contains(candidate));
            occupied.insert(name.clone());
            name
        })
        .collect();
    parts.join("_")
}
