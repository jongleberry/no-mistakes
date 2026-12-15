use crate::schema_state::{
    SchemaCoverageCategory as Cat, SchemaProvenance, SchemaRelationKind, SchemaState,
};

pub(in crate::schema_state::replay) fn retain_candidates(
    state: &mut SchemaState,
    old: &(String, String),
    new: (String, String),
    provenance: &SchemaProvenance,
) -> bool {
    let original = &state.relations[old];
    if !matches!(
        original.kind,
        SchemaRelationKind::Table | SchemaRelationKind::ForeignTable
    ) || original.partition_of.is_none()
        || !original.coverage.partitions.is_proven()
        || !original.possible_replacements.is_empty()
        || state.relations.contains_key(&new)
    {
        return false;
    }
    let reason = "conditional partition rename may leave either relation name";
    // Both names share the known parent, but neither name is certain to survive.
    let mut renamed = original.clone();
    renamed.schema.clone_from(&new.0);
    renamed.name.clone_from(&new.1);
    let original = state.relations.get_mut(old).expect("known partition");
    for (candidate, peer) in [(original, new.clone()), (&mut renamed, old.clone())] {
        candidate.mark_possible_removal(reason, provenance);
        for category in [
            Cat::Columns,
            Cat::Constraints,
            Cat::Indexes,
            Cat::Triggers,
            Cat::Rls,
        ] {
            candidate.mark_unknown(category, reason, provenance);
        }
        candidate.record_partition_rename(peer);
    }
    state.retain_possible_inheritance_parent_rename(old, &new);
    state.relations.insert(new.clone(), renamed);
    for key in [old.clone(), new] {
        state.sync_relation_namespace(&key);
        state.possibly_removed_tables.insert(key.clone());
        super::super::resolve::record_query_catalog_gap(state, key, &Cat::ALL, reason, provenance);
    }
    super::super::dependencies::invalidate_referencing_constraints(
        state,
        Some(old.clone()),
        reason,
        provenance,
    );
    true
}
