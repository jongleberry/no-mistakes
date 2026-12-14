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
    page_caps: &[
        "maxPages",
        "MAX_PAGES",
        "pageCount <",
        "pageCount >=",
        "pages <",
        "pages >=",
        "page <",
        "page >=",
        "for (let ",
        "take(",
    ],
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
    retry_caps: &[
        "maxRetries",
        "MAX_RETRIES",
        "maxAttempts",
        "MAX_ATTEMPTS",
        "attempt <",
        "attempt >=",
        "attempts <",
        "attempts >=",
        "retries <",
        "retries >=",
        "for (let ",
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

/// Classify pagination, unprocessed batch handling, retry loops, and post-read
/// filtering from the enclosing function/block source slice around an operation.
pub fn apply_block_context(
    fact: &mut DynamoOperationFact,
    block_text: &str,
    loop_header_text: Option<&str>,
    in_for_await_paginator: bool,
    direct_return: bool,
) {
    if in_for_await_paginator {
        fact.pagination = if has_any(block_text, TS_TOKENS.page_caps) {
            DynamoPaginationState::BoundedLoop
        } else {
            DynamoPaginationState::UnboundedPaginator
        };
    }
    apply_common_block_context(
        fact,
        block_text,
        loop_header_text,
        &TS_TOKENS,
        in_for_await_paginator,
        direct_return,
    );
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
