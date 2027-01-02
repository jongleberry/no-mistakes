use super::{ExportEnd, FollowedExport, FollowedExportCandidates, Walk};

impl<R> Walk<'_, R> {
    pub(super) fn finish(mut self) -> FollowedExportCandidates {
        let candidates = self
            .origins
            .iter()
            .map(|(origin, _, _)| origin.clone())
            .collect();
        let unread: Vec<_> = self.no_facts.iter().cloned().collect();
        let unresolved = self.unresolved;
        let (end, origin_requested, via_bound_default) =
            if self.origins.len() == 1 && self.no_facts.is_empty() {
                let (origin, requested, via_bound_default) = self.origins.remove(0);
                (
                    Some(ExportEnd::Origin(origin)),
                    Some(requested),
                    via_bound_default,
                )
            } else if self.origins.is_empty() {
                let end = unread
                    .first()
                    .cloned()
                    .map(|file| ExportEnd::NoFacts { file });
                (end, None, false)
            } else {
                (None, None, false)
            };
        let public_unread = if self.origins.is_empty() {
            unread.clone()
        } else {
            Vec::new()
        };
        FollowedExportCandidates {
            followed: FollowedExport {
                end,
                origin_requested,
                via_bound_default,
                seen: self.seen.into_iter().collect(),
                unread: public_unread,
            },
            candidates,
            unread,
            unresolved,
        }
    }
}
