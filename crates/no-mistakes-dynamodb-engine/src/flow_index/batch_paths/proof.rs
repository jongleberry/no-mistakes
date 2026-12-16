use super::{BatchPaths, BatchProof, Binding, FlowIndex, Request};

impl BatchPaths {
    pub fn proof(
        &self,
        flow: &FlowIndex,
        call: usize,
        request: &Request,
        subset: u8,
    ) -> Option<BatchProof> {
        if self.unproven_update {
            return Some(BatchProof::Unproven);
        }
        let edges = || self.live.iter().chain(&self.continuing);
        let outgoing = || edges().filter(|path| path.send == Some(call));
        if self.conditional_expression && self.unsupported {
            return Some(BatchProof::Unproven);
        }
        outgoing().next()?;
        let alternate = edges().any(|path| {
            path.send
                .is_some_and(|other| other != call && flow.same_batch_request(other, request))
        });
        let carries_subset = |path: &super::Path| matches!(path.after.get(request), Some(Some(Binding::Subset(source, field))) if *source == call && field & subset != 0);
        // A helper or object reconstruction proves a write, but neither
        // its contents nor a resend. Counted updates reunite the edges.
        if !self.unsupported
            && !alternate
            && outgoing().any(carries_subset)
            && outgoing().any(|path| {
                matches!(
                    path.after.get(request),
                    Some(Some(Binding::Call(_) | Binding::Written))
                )
            })
            && edges().all(|path| !path.before.contains_key(request))
            && outgoing().all(|path| path.after.contains_key(request))
        {
            return Some(BatchProof::Unproven);
        }
        let expression_skips_write = self.conditional_expression
            && outgoing().any(carries_subset)
            && outgoing().any(|path| !carries_subset(path));
        let restores_after_child = self.conditional_expression && self.summarized_child;
        if !self.guard
            && !self.labeled
            && !alternate
            && !expression_skips_write
            && !restores_after_child
        {
            return None;
        }
        if self.unsupported {
            return Some(BatchProof::Unproven);
        }

        // A skipped iteration preserves the carried subset only if it leaves
        // the queue alone. A path that sends can replace it before that send.
        if edges().any(|path| path.before.contains_key(request))
            || outgoing().any(|path| !carries_subset(path))
        {
            return Some(if restores_after_child {
                BatchProof::Unproven
            } else {
                BatchProof::FullBatch
            });
        }
        let incoming = edges().filter(|path| {
            path.send
                .is_some_and(|other| flow.same_batch_request(other, request))
        });
        let backoff = incoming.clone().all(|path| path.delayed_before)
            || (outgoing().all(|path| path.delayed_after)
                && (!self.guard
                    || edges()
                        .filter(|path| path.send.is_none())
                        .all(|path| path.delayed_before)));
        Some(BatchProof::Subset { backoff })
    }
}
