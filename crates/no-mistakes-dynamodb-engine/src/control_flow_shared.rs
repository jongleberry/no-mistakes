use crate::facts::{
    DynamoBatchUnprocessedState as Batch, DynamoOpKind, DynamoOperationFact,
    DynamoPaginationState as Pagination, DynamoRetryState as Retry, StaticValue,
};
use crate::flow_index::batch_paths::BatchProof;
use crate::flow_index::{Binding, FlowIndex, Loop, Response};

pub(crate) fn has_any(text: &str, patterns: &[&str]) -> bool {
    patterns.iter().any(|p| text.contains(p))
}

impl FlowIndex {
    fn batch_proof(&self, scope: &Loop, response: &Response, call: usize) -> Option<BatchProof> {
        match response.requests.as_slice() {
            [Some(request)] => scope.batch_paths.proof(self, call, request),
            _ => None,
        }
    }

    pub fn classify(
        &self,
        fact: &mut DynamoOperationFact,
        call: usize,
        loop_key: Option<usize>,
        direct_return: bool,
        take: bool,
    ) {
        let empty_response = Response::default();
        let empty_loop = Loop::default();
        let response = self.calls.get(&call).unwrap_or(&empty_response);
        let scope = loop_key
            .and_then(|key| self.loops.get(&key))
            .unwrap_or(&empty_loop);
        let (lost, stripped) = response.field_loss(fact.operation);
        let returned = direct_return || (response.returned && !lost);
        let token = response.token && !lost;
        match fact.operation {
            DynamoOpKind::PaginateQuery | DynamoOpKind::PaginateScan => {
                fact.pagination = pagination(
                    take || response.take
                        || (fact.language == crate::facts::DynamoLanguage::TypeScript
                            && scope.bounded),
                )
            }
            DynamoOpKind::Query | DynamoOpKind::Scan => {
                fact.pagination = if fact.in_loop
                    && response
                        .cursor
                        .as_ref()
                        .is_some_and(|key| scope.reaches(key, Binding::Token(call)))
                {
                    pagination(scope.bounded)
                } else if returned
                    || matches!(fact.limit, StaticValue::Known(1))
                    || (token && !matches!(fact.limit, StaticValue::Unknown))
                {
                    Pagination::SinglePageExplicit
                } else if token {
                    Pagination::ContinuationTokenHandled
                } else if response.items || lost {
                    Pagination::ContinuationTokenDropped
                } else {
                    Pagination::Unknown
                };
            }
            DynamoOpKind::BatchGetItem | DynamoOpKind::BatchWriteItem => {
                fact.unprocessed =
                    self.classify_batch(fact, response, call, scope, returned, (lost, stripped));
                return;
            }
            _ => {}
        }
        if fact.in_loop && scope.retry {
            fact.retry = retry(scope);
        }
    }

    fn classify_batch(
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
        if returned {
            Batch::ReturnedToCaller
        } else if lost
            || !response.unprocessed
            || (response.chunk_request && response.batch_stripped)
        {
            Batch::Discarded
        } else if !fact.in_loop {
            Batch::Unknown
        } else if let Some(proof) = self.batch_proof(scope, response, call) {
            match proof {
                BatchProof::Subset { backoff } => {
                    fact.retry = retry_with_backoff(scope, backoff);
                    Batch::HandledOnlyUnprocessed
                }
                BatchProof::Unproven => {
                    fact.retry = Retry::Unknown;
                    Batch::Unknown
                }
                BatchProof::FullBatch => {
                    fact.retry = Retry::RetryingFullBatch;
                    Batch::RetriedFullBatch
                }
            }
        } else if response.subset_retry(scope, call) {
            fact.retry = retry(scope);
            Batch::HandledOnlyUnprocessed
        } else if response.full_batch(scope, call) {
            fact.retry = Retry::RetryingFullBatch;
            Batch::RetriedFullBatch
        } else {
            // A helper or alias may transform the subset before the next send.
            Batch::Unknown
        }
    }
}

impl Loop {
    // Reject resets and same-named loop locals, even when one write advances.
    pub fn single_write(&self, counter: &str) -> bool {
        self.writes
            .iter()
            .filter(|((id, _), _)| id == counter)
            .map(|(_, count)| count)
            .sum::<usize>()
            == 1
    }
}

fn pagination(bounded: bool) -> Pagination {
    if bounded {
        Pagination::BoundedLoop
    } else {
        Pagination::UnboundedPaginator
    }
}

fn retry(scope: &Loop) -> Retry {
    retry_with_backoff(scope, scope.backoff)
}

fn retry_with_backoff(scope: &Loop, backoff: bool) -> Retry {
    if !scope.bounded {
        Retry::UnboundedLoop
    } else if backoff {
        Retry::BoundedWithBackoff
    } else {
        Retry::BoundedImmediate
    }
}

impl Response {
    pub fn subset_retry(&self, scope: &Loop, call: usize) -> bool {
        matches!(self.requests.as_slice(), [Some(id)] if scope.reaches(id, Binding::Subset(call)))
    }

    pub fn full_batch(&self, scope: &Loop, call: usize) -> bool {
        if scope.terminal && scope.first_continue.is_none() {
            return false;
        }
        self.fixed_request
            || (!self.requests.is_empty()
                && self.requests.iter().all(|item| {
                    item.as_ref().is_some_and(|id| {
                        !scope.writes.contains_key(id)
                            || scope.overwritten.contains(&(call, id.clone()))
                            || scope.mixed_subset(id, call)
                    })
                }))
    }

    pub fn observe(&mut self, field: &str) {
        match field {
            "Items" | "items" => self.items = true,
            "LastEvaluatedKey" | "last_evaluated_key" => self.token = true,
            "UnprocessedKeys" | "UnprocessedItems" | "unprocessed_keys" | "unprocessed_items" => {
                self.unprocessed = true
            }
            _ => {}
        }
    }
}
