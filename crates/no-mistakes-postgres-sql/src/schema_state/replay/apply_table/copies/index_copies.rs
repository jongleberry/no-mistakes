use super::{LikeIndexCopy, RelationKey, SchemaProvenance, SchemaState};
use crate::schema_state::replay::alter::partition::{copy_indexes, CopyMode, OccupiedIndexNames};

pub(in crate::schema_state::replay::apply_table) fn indexes(
    state: &mut SchemaState,
    key: &RelationKey,
    partition_of: Option<RelationKey>,
    likes: Vec<LikeIndexCopy>,
    provenance: &SchemaProvenance,
) {
    let mut occupied = OccupiedIndexNames::default();
    if let Some(parent) = partition_of {
        copy_indexes(
            state,
            &parent,
            key,
            CopyMode::Partition,
            &mut occupied,
            provenance,
        );
    }
    for copy in likes {
        copy_indexes(
            state,
            &copy.source,
            key,
            CopyMode::Like {
                comments: copy.comments,
            },
            &mut occupied,
            &copy.provenance,
        );
    }
}
