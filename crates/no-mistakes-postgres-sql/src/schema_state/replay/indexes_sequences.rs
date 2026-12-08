mod index_names;
mod opclass;
pub(super) mod ownership;
use super::resolve;
use crate::schema_state::events::{SqlQualifiedName, SqlSchemaCreateIndex};
use crate::schema_state::model::{
    OpaqueSchemaStatement, SchemaCoverageCategory, SchemaProvenance, SchemaRelationKind,
};
use crate::schema_state::objects::{SchemaIndex, SchemaIndexKey, SchemaSequence};
use crate::schema_state::SchemaState;
pub(super) use index_names::{index_owner, opaque_index};
use ownership::resolve_owner;

pub(super) fn create_index(
    state: &mut SchemaState,
    index: &SqlSchemaCreateIndex,
    provenance: &SchemaProvenance,
) {
    let Some(key) = resolve::relation_key(state, &index.table) else {
        let schema = resolve::creation_schema(state, index.table.schema.as_deref());
        state.opaque_statements.push(OpaqueSchemaStatement {
            file: provenance.file.clone(),
            line: provenance.line,
            reason: "CREATE INDEX target table is not defined in replayed migrations".to_string(),
            target: Some((schema, index.table.name.clone())),
            categories: vec![SchemaCoverageCategory::Indexes],
        });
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
    let name = if let Some(explicit) = &index.name {
        explicit.name.clone()
    } else if let Some(allocated) = super::names::allocate_index_name(state, &key.0, &key.1, index)
    {
        allocated
    } else {
        resolve::apply_opaque(
            state,
            Some(&index.table),
            &[SchemaCoverageCategory::Indexes],
            "unnamed index name may collide with a view dropped by CASCADE",
            provenance,
        );
        return;
    };
    if index.if_not_exists && resolve::schema_name_taken(state, &key.0, &name) {
        return;
    }
    let creation_order = state.allocate_index_order();
    let rel = state.relations.get_mut(&key).expect("resolved index owner");
    let btree = index.access_method.eq_ignore_ascii_case("btree");
    let columns_proven = rel.coverage.columns.is_proven();
    let keys = index
        .keys
        .iter()
        .map(|key| {
            let opclass_supported = match (&key.opclass, &key.column) {
                (None, Some(_)) => true,
                (Some(op), Some(col_name)) if columns_proven => rel
                    .columns
                    .iter()
                    .find(|c| &c.name == col_name)
                    .is_some_and(|col| opclass::is_default_btree_opclass(col, op)),
                _ => false,
            };
            SchemaIndexKey {
                column: key.column.clone(),
                expression: key.expression.clone(),
                opclass: key.opclass.clone(),
                descending: key.descending,
                nulls_first: key.nulls_first,
                ordering_supported: btree && opclass_supported,
            }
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
    state.index_owners.insert(&key, &name);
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
    if let Some(owner) = &dropped_owner {
        state
            .relations
            .get_mut(owner)
            .expect("resolved index owner")
            .indexes
            .remove(&name.name);
        state.index_owners.remove(owner, &name.name);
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
