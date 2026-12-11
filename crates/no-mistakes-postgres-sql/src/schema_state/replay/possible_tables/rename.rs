use super::{resolve, Cat, Kind, SchemaProvenance, SchemaState, SqlQualifiedName};

pub(super) fn rename_parts(event: &Kind) -> Option<(&SqlQualifiedName, &str)> {
    match event {
        Kind::AlterTable {
            table,
            mutation: crate::schema_state::SqlSchemaTableMutation::RenameTable { new },
            ..
        }
        | Kind::OpaqueAlter {
            table,
            rename_target: Some(new),
            ..
        } => Some((table, new)),
        _ => None,
    }
}

pub(super) fn record_rename(
    state: &mut SchemaState,
    candidates: impl IntoIterator<Item = (String, String)>,
    new: &str,
    provenance: &SchemaProvenance,
) {
    for key in candidates {
        if key.1 == new {
            continue;
        }
        let mut parents = state.possible_tables.get(&key).cloned().unwrap_or_default();
        let mut kinds = state
            .possible_creation_kinds
            .get(&key)
            .cloned()
            .unwrap_or_default();
        if let Some(relation) = state.relations.get(&key) {
            kinds.push(relation.kind);
            parents.extend(
                relation
                    .inherited_from
                    .iter()
                    .chain(&relation.partition_of)
                    .cloned(),
            );
            state.possibly_removed_tables.insert(key.clone());
        }
        super::super::apply_table::invalidate_dropped_name(state, Some(&key.0), new);
        let destination = (key.0.clone(), new.to_owned());
        state.retain_possible_inheritance_parent_rename(&key, &destination);
        for kind in kinds {
            state.record_possible_creation_kind(destination.clone(), kind);
        }
        state
            .possible_tables
            .entry(destination)
            .or_default()
            .extend(parents);
        let name = SqlQualifiedName {
            schema: Some(key.0),
            name: new.to_owned(),
        };
        resolve::apply_scoped_opaque(
            state,
            &name,
            &Cat::ALL,
            "rename destination depends on conditional table presence",
            provenance,
        );
    }
}
