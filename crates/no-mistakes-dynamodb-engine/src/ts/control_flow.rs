use crate::control_flow_shared::{apply_common_block_context, has_any, ControlFlowTokens};
use crate::facts::{DynamoOperationFact, DynamoPaginationState};

const TS_TOKENS: ControlFlowTokens = ControlFlowTokens {
    cursor_header: &[
        "LastEvaluatedKey",
        "ExclusiveStartKey",
        "cursor",
        "nextKey",
        "lastKey",
    ],
    cursor_block_pair: ("LastEvaluatedKey", "ExclusiveStartKey"),
    evaluated_key: "LastEvaluatedKey",
    items_tokens: &[".Items", "Items"],
    unprocessed_keys: &["UnprocessedKeys", "UnprocessedItems"],
    retry_subset_tokens: &[
        "= res.Unprocessed",
        "= result.Unprocessed",
        "= response.Unprocessed",
        "unprocessed =",
        "pending =",
        "remaining =",
    ],
    retry_triggers: &[
        "catch",
        "retry",
        "attempt",
        "ProvisionedThroughputExceeded",
        "TransactionConflict",
    ],
    backoff_tokens: &[
        "sleep(",
        "delay(",
        "backoff",
        "Backoff",
        "setTimeout(",
        "jitter",
    ],
    post_filter_tokens: &[
        ".Items?.filter(",
        ".Items.filter(",
        "items.filter(",
        "rows.filter(",
    ],
    returns_raw_query: |text| returns_whole_response(text, false),
    returns_raw_batch: |text| returns_whole_response(text, true),
};

use super::visit::TsCollector;
use oxc_span::Span;
impl<'a> TsCollector<'a> {
    pub(super) fn span_str(&self, span: Span) -> &'a str {
        self.source
            .get(span.start as usize..span.end as usize)
            .unwrap_or_default()
    }

    pub(super) fn finish_fact(&mut self, mut fact: DynamoOperationFact, span: Span) {
        fact.in_loop = self.loop_depth > 0;
        let block = self
            .scope_stack
            .last()
            .map_or(self.source, |s| self.span_str(*s));
        let hdr = self.loop_header.map(|s| self.span_str(s));
        let direct_return = self.direct_return_call_start == Some(span.start);
        let bounded = self
            .scope_stack
            .last()
            .is_some_and(|s| self.evidence.bounded.contains(&s.start));
        if self.for_await_paginator {
            fact.pagination = if bounded {
                DynamoPaginationState::BoundedLoop
            } else {
                DynamoPaginationState::UnboundedPaginator
            };
        }
        apply_common_block_context(
            &mut fact,
            block,
            hdr,
            &TS_TOKENS,
            bounded,
            self.evidence.responses.get(&span.start),
            direct_return,
        );
        if let Some(fn_name) = &self.current_fn {
            self.wrapper_ops
                .entry(fn_name.clone())
                .or_insert(fact.operation);
        }
        self.operations.record(span, fact);
    }
}
fn returns_whole_response(text: &str, include_batch: bool) -> bool {
    text.lines().map(str::trim).any(|t| {
        if !t.starts_with("return ") {
            return false;
        }
        let body = t.trim_start_matches("return ").trim_end_matches(';').trim();
        let whole_var = matches!(body, "res" | "result" | "response");
        if include_batch {
            whole_var
                || body == "batch"
                || body.contains("UnprocessedKeys")
                || body.contains("UnprocessedItems")
                || has_any(body, &["res.", "result.", "response.", "unprocessed"])
                || (body.starts_with('{') && has_any(body, &["res", "result", "response", "batch"]))
        } else {
            whole_var
        }
    })
}
