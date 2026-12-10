use super::Kind;
use crate::schema_state::SqlQualifiedName;

pub(in crate::schema_state::replay) fn mark_opaque_partition(
    state: &mut crate::schema_state::SchemaState,
    kind: &Kind,
    provenance: &crate::schema_state::SchemaProvenance,
) {
    use crate::schema_state::SchemaCoverageCategory as Cat;
    let Kind::OpaqueAlter {
        partition: Some(partition),
        reason,
        ..
    } = kind
    else {
        return;
    };
    let mut bindings = super::super::possible_tables::bindings(state, partition);
    if bindings.is_empty() {
        bindings.push((
            super::super::resolve::creation_schema(state, partition.schema.as_deref()),
            partition.name.clone(),
        ));
    }
    for (schema, name) in bindings {
        super::super::resolve::apply_scoped_opaque(
            state,
            &SqlQualifiedName {
                schema: Some(schema),
                name,
            },
            &[
                Cat::Partitions,
                Cat::Indexes,
                Cat::Constraints,
                Cat::Columns,
                Cat::Triggers,
            ],
            reason,
            provenance,
        );
    }
}
