use super::{BTreeSet, SchemaState};

type RelationKey = (String, String);

pub(super) fn possible_cascades(
    state: &SchemaState,
    dropped: &BTreeSet<RelationKey>,
) -> BTreeSet<RelationKey> {
    // A dependency bound before the rename may still name the other candidate.
    dropped
        .iter()
        .filter_map(|key| {
            let peer = state.relations.get(key)?.rename_peer()?;
            (!dropped.contains(peer)).then_some([key.clone(), peer.clone()])
        })
        .flatten()
        .collect()
}
