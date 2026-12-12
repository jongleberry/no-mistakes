use super::{Cat, SchemaProvenance};
use crate::schema_state::SchemaRelation;

#[derive(Clone, Copy)]
pub(super) enum AttachmentGap {
    UnresolvedPrimary,
    UnprovenIndex { constraint_backed: bool },
}

pub(super) fn mark_attachment_unknown(
    relation: &mut SchemaRelation,
    gap: AttachmentGap,
    provenance: &SchemaProvenance,
) {
    let reason = "partition index attachment depends on unproven index metadata";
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
}
