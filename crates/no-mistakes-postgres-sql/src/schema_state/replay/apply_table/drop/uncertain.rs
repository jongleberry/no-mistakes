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
