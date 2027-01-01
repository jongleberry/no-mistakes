mod batch;

use crate::facts::{
    DynamoOpKind, DynamoOperationFact, DynamoPaginationState as Pagination,
    DynamoRetryState as Retry, StaticValue,
};
use crate::flow_index::{Binding, FlowIndex, Loop, Response, ITEMS, KEYS};

pub(crate) fn has_any(text: &str, patterns: &[&str]) -> bool {
    patterns.iter().any(|p| text.contains(p))
}

impl FlowIndex {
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
                );
            }
            DynamoOpKind::Query | DynamoOpKind::Scan => {
                fact.ambiguous_pagination_response =
                    response.ambiguous_items && !matches!(fact.limit, StaticValue::Known(1));
                fact.pagination = if fact.in_loop
                    && response
                        .cursor
                        .as_ref()
                        .is_some_and(|key| scope.reaches(key, Binding::Token(call)))
                {
                    pagination(scope.bounded)
                } else if matches!(fact.limit, StaticValue::Known(1)) {
                    Pagination::SinglePageExplicit
                } else if response.definite_items_return {
                    fact.ambiguous_pagination_response = false;
                    Pagination::ContinuationTokenDropped
                } else if returned || (token && !matches!(fact.limit, StaticValue::Unknown)) {
                    Pagination::SinglePageExplicit
                } else if token {
                    Pagination::ContinuationTokenHandled
                } else if lost || (response.items && !response.ambiguous_items) {
                    // A helper may use the key as ExclusiveStartKey, but it
                    // cannot undo a known loss on another path.
                    if !lost
                        && fact.judged_at_definition
                        && response.helper_received_key
                        && !response.exit_owes_key
                    {
                        fact.ambiguous_pagination_response = true;
                        Pagination::Unknown
                    } else {
                        Pagination::ContinuationTokenDropped
                    }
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
}

impl Loop {
    pub(crate) fn may_repeat(&self) -> bool {
        !self.terminal || self.first_continue.is_some()
    }

    // Reject resets and same-named loop locals, even when one write advances.
    pub fn single_write(&self, counter: &str) -> bool {
        !self.written_untracked(counter)
            && self
                .writes
                .iter()
                .filter(|((id, _), _)| id == counter)
                .map(|(_, count)| count)
                .sum::<usize>()
                == 1
    }

    // A limit that the loop writes can move ahead of the counter. By name, so a
    // limit declared in the loop does not count either.
    pub fn keeps(&self, limit: &str) -> bool {
        !self.written_untracked(limit) && !self.writes.keys().any(|(id, _)| id == limit)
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
        matches!(self.requests.as_slice(), [Some(id)] if !scope.child_writes.contains_key(id) && scope.reaches(id, Binding::Subset(call, ITEMS | KEYS)))
    }

    pub fn full_batch(&self, scope: &Loop, call: usize) -> bool {
        if !scope.may_repeat() {
            return false;
        }
        self.fixed_request
            || (!self.requests.is_empty()
                && self.requests.iter().all(|item| {
                    item.as_ref().is_some_and(|id| {
                        !scope.untracked_writes.contains(id)
                            && (!scope.writes.contains_key(id)
                                || scope.overwritten.contains(&(call, id.clone()))
                                || scope.child_writes.contains_key(id)
                                || scope.mixed_subset(id, call))
                    })
                }))
    }

    pub fn observe(&mut self, field: &str) {
        match field {
            "Items" | "items" => self.items = true,
            "LastEvaluatedKey" | "last_evaluated_key" => self.token = true,
            "UnprocessedKeys" | "UnprocessedItems" | "unprocessed_keys" | "unprocessed_items" => {
                self.unprocessed = true;
            }
            _ => {}
        }
    }
}
