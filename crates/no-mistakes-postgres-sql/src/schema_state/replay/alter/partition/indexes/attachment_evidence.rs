use super::{Cat, RelationKey, SchemaProvenance, SchemaState};

#[derive(Clone, Copy)]
pub(super) enum AttachmentGap {
    UnresolvedPrimary,
    UnprovenIndex { constraint_backed: bool },
}

pub(super) fn mark_attachment_unknown(
    state: &mut SchemaState,
    target: &RelationKey,
    gap: AttachmentGap,
    provenance: &SchemaProvenance,
) {
    let reason = "partition index attachment depends on unproven index metadata";
    let relation = state.relations.get_mut(target).expect("existing partition");
    match gap {
        AttachmentGap::UnresolvedPrimary => {
            for index in relation.indexes.values_mut().filter(|index| index.primary) {
                index.attachment_unknown = index.partition_of.is_none();
            }
            relation
                .coverage
                .mark_unknown(Cat::Indexes, reason, provenance);
            relation
                .coverage
                .mark_primary_key_unknown(reason, provenance);
        }
        AttachmentGap::UnprovenIndex { constraint_backed } => {
            relation.mark_unknown(Cat::Indexes, reason, provenance);
            if constraint_backed {
                relation.mark_unknown(Cat::Constraints, reason, provenance);
            }
        }
    }
    state.sync_relation_namespace(target);
}
