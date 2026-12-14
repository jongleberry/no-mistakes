use crate::control_flow_shared::{apply_common_block_context, has_any, ControlFlowTokens};
use crate::facts::{DynamoOpKind, DynamoOperationFact, DynamoPaginationState};

const RUST_TOKENS: ControlFlowTokens = ControlFlowTokens {
    cursor_header: &["last_evaluated_key", "exclusive_start_key", "cursor"],
    cursor_block_pair: ("last_evaluated_key", "exclusive_start_key"),
    evaluated_key: "last_evaluated_key",
    page_caps: &[
        "max_pages",
        "MAX_PAGES",
        "page_count <",
        "page_count >=",
        "pages <",
        "pages >=",
        ".take(",
        "0..",
    ],
    items_tokens: &[".items()", ".items"],
    unprocessed_keys: &["unprocessed_keys", "unprocessed_items"],
    retry_subset_tokens: &[
        "set_request_items",
        "pending =",
        "remaining =",
        "unprocessed =",
    ],
    retry_triggers: &[
        "retry",
        "attempt",
        "TransactionConflict",
        "ProvisionedThroughputExceeded",
    ],
    retry_caps: &[
        "max_retries",
        "MAX_RETRIES",
        "max_attempts",
        "MAX_ATTEMPTS",
        "attempt <",
        "attempt >=",
        "retries <",
        "retries >=",
        "for _ in 0..",
        "for attempt in 0..",
    ],
    backoff_tokens: &["sleep(", "backoff", "delay(", "jitter"],
    post_filter_tokens: &[
        ".items().iter().filter(",
        ".items.into_iter().filter(",
        ".items().into_iter().filter(",
        "items.iter().filter(",
        "items.into_iter().filter(",
    ],
    returns_raw_query: |text| {
        text.contains("Ok(res)") || text.contains("Ok(response)") || text.contains("Ok(output)")
    },
    returns_raw_batch: |text| {
        text.lines().map(str::trim).any(|t| {
            (t.starts_with("Ok(") || t.starts_with("return "))
                && has_any(
                    t,
                    &[
                        "Ok(res)",
                        "Ok(resp)",
                        "Ok(response)",
                        "Ok(output)",
                        "unprocessed_keys",
                        "unprocessed_items",
                        "unprocessed",
                    ],
                )
        })
    },
};

/// Classify pagination, unprocessed batch handling, retry loops, and post-read
/// filtering from the enclosing Rust function/block source slice.
pub(super) fn apply_rust_block_context(
    fact: &mut DynamoOperationFact,
    chain_names: &[String],
    block_text: &str,
    loop_header_text: Option<&str>,
    saved_paginator: bool,
    direct_return: bool,
) {
    let is_paginator = saved_paginator || chain_names.iter().any(|n| n == "into_paginator");
    if is_paginator {
        fact.operation = match fact.operation {
            DynamoOpKind::Scan => DynamoOpKind::PaginateScan,
            DynamoOpKind::Query => DynamoOpKind::PaginateQuery,
            other => other,
        };
        let bounded = chain_names.iter().any(|n| n == "take")
            || has_any(block_text, RUST_TOKENS.page_caps)
            || loop_header_text.is_some_and(|h| has_any(h, RUST_TOKENS.page_caps));
        fact.pagination = if bounded {
            DynamoPaginationState::BoundedLoop
        } else {
            DynamoPaginationState::UnboundedPaginator
        };
    }
    apply_common_block_context(
        fact,
        block_text,
        loop_header_text,
        &RUST_TOKENS,
        is_paginator,
        direct_return,
    );
}
