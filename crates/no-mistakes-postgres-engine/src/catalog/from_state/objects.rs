use super::super::snapshot::{SnapshotColumn, SnapshotIndex, SnapshotIndexKey};
use super::pg_quote_ident;
use no_mistakes_postgres_sql::{SchemaColumn, SchemaGeneratedKind, SchemaIndex};

pub(super) fn convert_column(col: &SchemaColumn, ordinal_position: u32) -> SnapshotColumn {
    SnapshotColumn {
        data_type: col.data_type.clone(),
        nullable: col.nullable,
        default_expression: col.default_expression.clone(),
        generated: col.generated.map(|kind| match kind {
            SchemaGeneratedKind::Stored => "stored".to_string(),
            SchemaGeneratedKind::Virtual => "virtual".to_string(),
        }),
        generated_expression: col.generated_expression.clone(),
        identity: col.identity.map(|kind| kind.pg_code().to_string()),
        comment: col.comment.clone(),
        ordinal_position,
    }
}

pub(in crate::catalog) fn convert_index(index: &SchemaIndex) -> SnapshotIndex {
    SnapshotIndex {
        immediate: Some(index.immediate),
        live: Some(true),
        access_method: index.access_method.clone(),
        unique: index.unique,
        primary: index.primary,
        constraint_backed: index.constraint_backed,
        attached_partition: None,
        valid: true,
        ready: true,
        keys: index
            .keys
            .iter()
            .map(|key| SnapshotIndexKey {
                ordering_supported: Some(key.ordering_supported),
                column: key.column.clone(),
                expression: key
                    .column
                    .as_deref()
                    .map_or_else(|| key.expression.clone(), pg_quote_ident),
                descending: key.descending,
                nulls_first: key.nulls_first,
            })
            .collect(),
        include_columns: index.include_columns.clone(),
        predicate: index.predicate.clone(),
        definition: index.definition.clone(),
    }
}
