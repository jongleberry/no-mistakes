use super::{resolve, BTreeSet, SchemaProvenance, SchemaState, SqlQualifiedName};
use crate::schema_state::SchemaCoverageCategory as Cat;

type RelationKey = (String, String);

pub(super) fn retain_surviving_child(
    state: &mut SchemaState,
    key: RelationKey,
    dropped: &BTreeSet<RelationKey>,
    cascade: bool,
    provenance: &SchemaProvenance,
) {
    let relation = state.relations.get_mut(&key).expect("known descendant");
    let reason = "DROP TABLE parent cannot prove survival of child with unknown partition status";
    relation.mark_possible_removal(reason, provenance);
    if relation
        .partition_of
        .as_ref()
        .is_some_and(|parent| dropped.contains(parent))
    {
        relation.partition_of = None;
        relation.partition_default = false;
    }
    if cascade {
        relation
            .inherited_from
            .retain(|parent| !dropped.contains(parent));
    }
    let target = SqlQualifiedName {
        schema: Some(key.0),
        name: key.1,
    };
    resolve::apply_opaque(
        state,
        Some(&target),
        &[
            Cat::Columns,
            Cat::Constraints,
            Cat::Indexes,
            Cat::Triggers,
            Cat::Rls,
        ],
        reason,
        provenance,
    );
}

pub(super) fn remove_replacements_of_dropped_parents(
    state: &mut SchemaState,
    dropped: &BTreeSet<(String, String)>,
    cascade: bool,
    partial: &mut BTreeSet<(String, String)>,
) -> Vec<(String, String)> {
    let mut exhausted = Vec::new();
    for (key, relation) in &mut state.relations {
        let mut changed = false;
        relation.possible_replacements.retain_mut(|replacement| {
            replacement.retain_after_parent_drop(dropped, cascade, &mut changed)
        });
        if changed {
            relation.refresh_replacement_parents();
            if relation.replacement_only && relation.possible_replacements.is_empty() {
                exhausted.push(key.clone());
            } else if !dropped.contains(key) {
                relation.possibly_absent = true;
                state.possibly_removed_tables.insert(key.clone());
                partial.insert(key.clone());
            }
        }
    }
    exhausted
}
