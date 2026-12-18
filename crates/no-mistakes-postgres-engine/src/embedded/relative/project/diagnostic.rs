use super::super::PendingRelativeScope;
use super::kept_owner;
use crate::embedded::UnprovenMemberQuery;

pub(super) fn unproven_queries(
    pending: &mut PendingRelativeScope,
    kept: &[bool],
) -> Vec<UnprovenMemberQuery> {
    pending
        .calls
        .iter()
        .filter(|call| !pending.typed.proven.contains(&call.seq) && !kept_owner(kept, &call.owners))
        .filter_map(|call| pending.diagnostic_member_queries.remove(&call.seq))
        .collect()
}
