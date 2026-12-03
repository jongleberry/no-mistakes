use super::{SchemaProvenance, SchemaRelation};
use crate::schema_state::{SchemaIndex, SchemaIndexKey};

pub(super) fn insert_constraint_index(
    rel: &mut SchemaRelation,
    name: &str,
    columns: &[String],
    include_columns: &[String],
    primary: bool,
    immediate: bool,
    provenance: &SchemaProvenance,
) {
    let keys = columns
        .iter()
        .map(|col| SchemaIndexKey {
            column: Some(col.clone()),
            expression: crate::idents::pg_quote_ident(col),
            opclass: None,
            descending: false,
            nulls_first: false,
            ordering_supported: true,
        })
        .collect();
    let quote = crate::idents::pg_quote_ident;
    let quote_columns = |names: &[String]| {
        names
            .iter()
            .map(|name| quote(name))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut definition = format!(
        "CREATE UNIQUE INDEX {} ON {}.{} USING btree ({})",
        quote(name),
        quote(&rel.schema),
        quote(&rel.name),
        quote_columns(columns),
    );
    if !include_columns.is_empty() {
        definition.push_str(&format!(" INCLUDE ({})", quote_columns(include_columns)));
    }
    rel.indexes.insert(
        name.to_string(),
        SchemaIndex {
            comment: None,
            comment_provenance: None,
            name: name.to_string(),
            access_method: "btree".to_string(),
            unique: true,
            primary,
            constraint_backed: true,
            immediate,
            keys,
            include_columns: include_columns.to_vec(),
            predicate: None,
            definition,
            ast: None,
            partition_of: None,
            provenance: provenance.clone(),
        },
    );
}
