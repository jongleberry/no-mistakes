use super::retry_with_backoff;
use crate::facts::{
    DynamoBatchUnprocessedState as Batch, DynamoOperationFact, DynamoRetryState as Retry,
};
use crate::flow_index::batch_paths::BatchProof;
use crate::flow_index::{response_mask, CountedUpdate, FlowIndex, Loop, Response};

impl FlowIndex {
    fn batch_proof(
        &self,
        scope: &Loop,
        response: &Response,
        call: usize,
        subset: u8,
    ) -> Option<BatchProof> {
        match response.requests.as_slice() {
            [Some(request)] => scope
                .batch_paths
                .proof(self, call, request, subset)
                // An untracked write may have replaced the full batch.
                .filter(|proof| {
                    !matches!(proof, BatchProof::FullBatch)
                        || !scope.untracked_writes.contains(request)
                }),
            _ => None,
        }
    }

    pub(super) fn classify_batch(
        &self,
        fact: &mut DynamoOperationFact,
        response: &Response,
        call: usize,
        scope: &Loop,
        returned: bool,
        (lost, stripped): (bool, bool),
    ) -> Batch {
        let dropped = response.batch_lost
            || (response.chunk_request && scope.batch_paths.drops_leftovers(call));
        let returned = if response.chunk_request {
            (returned || response.returned || response.batch_forwarded) && !dropped
        } else {
            returned && !(fact.in_loop && stripped)
        };
        if response.bare_return_loss & response_mask(fact.operation) != 0 {
            Batch::Discarded
        } else if returned {
            Batch::ReturnedToCaller
        } else if lost
            || !response.unprocessed
            || (response.chunk_request && response.batch_stripped)
        {
            Batch::Discarded
        } else if !fact.in_loop {
            Batch::Unknown
        } else {
            self.classify_retry(fact, response, scope, call)
        }
    }

    fn classify_retry(
        &self,
        fact: &mut DynamoOperationFact,
        response: &Response,
        scope: &Loop,
        call: usize,
    ) -> Batch {
        if scope.exits_after_update {
            fact.unproven_counted_retry = true;
            return Batch::Discarded;
        }

        let update = response.counted_update(scope);
        let proof = self
            .batch_proof(scope, response, call, response_mask(fact.operation))
            .or_else(|| {
                if response.subset_retry(scope, call) {
                    Some(BatchProof::Subset {
                        backoff: scope.backoff,
                    })
                } else if response.full_batch(scope, call) {
                    Some(BatchProof::FullBatch)
                } else {
                    None
                }
            });
        match proof {
            Some(BatchProof::Subset { backoff }) => {
                if matches!((&scope.discarded_request, response.requests.as_slice()),
                    (Some(id), [Some(request)]) if id == request)
                {
                    fact.retry_exhaustion = Some(Batch::Discarded);
                }
                fact.retry = retry_with_backoff(scope, backoff);
                Batch::HandledOnlyUnprocessed
            }
            None | Some(BatchProof::FullBatch)
                if update.is_some_and(|update| update.restores_original) =>
            {
                fact.retry = Retry::RetryingFullBatch;
                Batch::RetriedFullBatch
            }
            Some(BatchProof::Unproven) => {
                fact.retry = Retry::Unknown;
                Batch::Unknown
            }
            _ if update.is_some() => {
                fact.unproven_counted_retry = true;
                Batch::Discarded
            }
            Some(BatchProof::FullBatch) => {
                fact.retry = Retry::RetryingFullBatch;
                Batch::RetriedFullBatch
            }
            // A helper or alias may transform the subset before the next send.
            None => Batch::Unknown,
        }
    }
}

impl Response {
    fn counted_update<'a>(&self, scope: &'a Loop) -> Option<&'a CountedUpdate> {
        scope.counted_update.as_ref().filter(|update| {
            self.requests
                .iter()
                .flatten()
                .any(|id| *id == update.request)
        })
    }
}
