use super::Kind;
use crate::schema_state::SqlQualifiedName;

pub(in crate::schema_state::replay) fn mark_opaque_partition(
    state: &mut crate::schema_state::SchemaState,
    kind: &Kind,
    provenance: &crate::schema_state::SchemaProvenance,
) {
    use crate::schema_state::SchemaCoverageCategory as Cat;
    let Kind::OpaqueAlter {
        table,
        partition: Some(partition),
        attaches_partition,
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
    if *attaches_partition {
        let parents = super::super::possible_tables::bindings(state, table);
        for child in &bindings {
            let target = SqlQualifiedName {
                schema: Some(child.0.clone()),
                name: child.1.clone(),
            };
            let known =
                state.relations.contains_key(child) || state.possible_tables.contains_key(child);
            if !known
                && (partition.schema.is_none()
                    || super::super::apply_table::is_proven_absent(state, &target))
            {
                continue;
            }
            state
                .possible_tables
                .entry(child.clone())
                .or_default()
                .extend(parents.iter().cloned());
        }
    }
    for (schema, name) in bindings {
        super::coverage::mark_partition_change(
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
