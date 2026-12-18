use super::super::PendingRelativeScope;
use super::kept_owner;
use crate::embedded::UnprovenMemberQuery;

pub(super) fn unproven_queries(
    pending: &mut PendingRelativeScope,
    kept: &[bool],
) -> Vec<UnprovenMemberQuery> {
    for call in &mut pending.calls {
        let Some(choice) = pending.typed.choices.remove(&call.seq) else {
            continue;
        };
        // The ordinary promotion path accepts any owner. Choices require all arms.
        call.owners.clear();
        let mut evidence = choice.evidence;
        let mut gap = choice.gap;
        // Type proof discharges only the property arms, never a sibling factory.
        if !choice.reads.is_empty() && !pending.typed.proven.remove(&call.seq) {
            continue;
        }
        for (owners, reason) in choice.groups {
            if kept_owner(kept, &owners)
                || owners
                    .iter()
                    .any(|id| pending.typed.forwarded_factories.contains(id))
            {
                evidence = true;
            } else {
                gap.get_or_insert(reason);
            }
        }
        if !evidence {
            pending.diagnostic_member_queries.remove(&call.seq);
        } else if let Some(reason) = gap {
            if let Some(site) = pending.diagnostic_member_queries.get_mut(&call.seq) {
                site.reason = Some(reason.into());
            }
        } else {
            pending.typed.proven.insert(call.seq);
        }
    }
    pending
        .calls
        .iter()
        .filter(|call| !pending.typed.proven.contains(&call.seq) && !kept_owner(kept, &call.owners))
        .filter_map(|call| pending.diagnostic_member_queries.remove(&call.seq))
        .collect()
}
