use super::super::snapshot::{SnapshotColumn, SnapshotIndex, SnapshotIndexKey};
use super::pg_quote_ident;
use no_mistakes_postgres_sql::{SchemaColumn, SchemaGeneratedKind, SchemaIndex};

/// Whitespace- and case-insensitive type spelling for snapshot comparisons.
pub(crate) fn normalize_type(data_type: &str) -> String {
    data_type
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

pub(in crate::catalog) fn convert_column(
    col: &SchemaColumn,
    ordinal_position: u32,
    schema: Option<&str>,
) -> SnapshotColumn {
    SnapshotColumn {
        collation: col.collation.clone(),
        data_type: format_data_type(col.catalog_data_type(), col.enum_type.as_ref(), schema),
        authored_array_type: col.catalog_array.as_ref().map(|_| col.data_type.clone()),
        type_uncertainty: col.type_uncertainty.clone(),
        database_type: None,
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
        attached_partition: index.attached_partition(),
        valid: true,
        ready: true,
        keys: index
            .keys
            .iter()
            .enumerate()
            .map(|(pos, key)| SnapshotIndexKey {
                expression_ast: index
                    .ast
                    .as_ref()
                    .and_then(|ast| ast.columns.get(pos))
                    .map(|col| &col.column.expr)
                    .filter(|expr| key.column.is_none() && expr.to_string() == key.expression)
                    .cloned()
                    .map(Box::new),
                ordering_supported: Some(key.ordering_supported),
                column: key.column.clone(),
                opclass: key.opclass.clone(),
                collation: key.collation.clone(),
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
        predicate_ast: index
            .ast
            .as_ref()
            .and_then(|ast| ast.predicate.as_ref())
            .filter(|p| Some(p.to_string()) == index.predicate)
            .cloned()
            .map(Box::new),
        definition: index.definition.clone(),
        predicate_requires_operator_identity: false,
        static_uniqueness: false,
        state_unobserved: false,
        migration_index_proof: false,
        migration_lookup_proof: false,
    }
}

pub(in crate::catalog) fn format_data_type(
    rendered: &str,
    enum_type: Option<&(String, String)>,
    schema: Option<&str>,
) -> String {
    format_signature_data_type(rendered, enum_type, None, schema)
}

pub(in crate::catalog) fn format_signature_data_type(
    rendered: &str,
    enum_type: Option<&(String, String)>,
    object_type: Option<&(String, String)>,
    schema: Option<&str>,
) -> String {
    match object_type.or(enum_type) {
        Some((owner, name)) => {
            let array = if rendered.ends_with("[]") { "[]" } else { "" };
            format!(
                "{}{array}",
                super::quote::format_type_reference(owner, name, schema)
            )
        }
        None => rendered.to_string(),
    }
}
