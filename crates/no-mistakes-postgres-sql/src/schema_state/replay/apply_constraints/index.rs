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
            expression: col.clone(),
            opclass: None,
            descending: false,
            nulls_first: false,
            ordering_supported: true,
        })
        .collect();
    rel.indexes.insert(
        name.to_string(),
        SchemaIndex {
            name: name.to_string(),
            access_method: "btree".to_string(),
            unique: true,
            primary,
            constraint_backed: true,
            immediate,
            keys,
            include_columns: include_columns.to_vec(),
            predicate: None,
            definition: format!(
                "CREATE UNIQUE INDEX {} ON {}.{} USING btree ({})",
                name,
                rel.schema,
                rel.name,
                columns.join(", ")
            ),
            provenance: provenance.clone(),
        },
    );
}
