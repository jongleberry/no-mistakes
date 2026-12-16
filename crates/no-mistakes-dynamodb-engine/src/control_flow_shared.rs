use crate::facts::{
    DynamoBatchUnprocessedState, DynamoOpKind, DynamoOperationFact, DynamoPaginationState,
    DynamoRetryState, StaticValue,
};
#[derive(Default)]
pub(crate) struct Response {
    pub items: bool,
    pub token: bool,
    pub cursor_removed: bool,
    pub unprocessed: bool,
    pub returned: bool,
    pub request: Option<(String, Option<u32>)>,
    pub subset: bool,
}

pub(crate) struct ControlFlowTokens {
    pub cursor_header: &'static [&'static str],
    pub cursor_block_pair: (&'static str, &'static str),
    pub evaluated_key: &'static str,
    pub items_tokens: &'static [&'static str],
    pub unprocessed_keys: &'static [&'static str],
    pub retry_subset_tokens: &'static [&'static str],
    pub retry_triggers: &'static [&'static str],
    pub backoff_tokens: &'static [&'static str],
    pub post_filter_tokens: &'static [&'static str],
    pub returns_raw_query: fn(&str) -> bool,
    pub returns_raw_batch: fn(&str) -> bool,
}

pub(crate) fn has_any(text: &str, patterns: &[&str]) -> bool {
    patterns.iter().any(|p| text.contains(p))
}

pub(crate) fn apply_common_block_context(
    fact: &mut DynamoOperationFact,
    block_text: &str,
    loop_header_text: Option<&str>,
    tokens: &ControlFlowTokens,
    bounded: bool,
    response: Option<&Response>,
    direct_return: bool,
) {
    if matches!(fact.operation, DynamoOpKind::Query | DynamoOpKind::Scan) {
        classify_query_or_scan(
            fact,
            block_text,
            loop_header_text,
            tokens,
            bounded,
            response,
        );
    }

    if matches!(
        fact.operation,
        DynamoOpKind::BatchGetItem | DynamoOpKind::BatchWriteItem
    ) {
        classify_batch_and_retry(fact, block_text, bounded, tokens, direct_return, response);
    } else if fact.in_loop && has_any(block_text, tokens.retry_triggers) {
        fact.retry = classify_loop_retry(block_text, bounded, tokens);
    }

    if fact.operation.is_read() && has_any(block_text, tokens.post_filter_tokens) {
        fact.post_read_filter = true;
    }
}

fn classify_query_or_scan(
    fact: &mut DynamoOperationFact,
    block_text: &str,
    loop_header_text: Option<&str>,
    tokens: &ControlFlowTokens,
    bounded: bool,
    response: Option<&Response>,
) {
    let in_cursor_loop = loop_header_text.is_some_and(|hdr| has_any(hdr, tokens.cursor_header))
        || (fact.in_loop
            && response.map_or_else(
                || block_text.contains(tokens.cursor_block_pair.0),
                |r| r.token,
            )
            && block_text.contains(tokens.cursor_block_pair.1));

    if in_cursor_loop {
        fact.pagination = if bounded {
            DynamoPaginationState::BoundedLoop
        } else {
            DynamoPaginationState::UnboundedPaginator
        };
        return;
    }

    let handles_token =
        response.map_or_else(|| block_text.contains(tokens.evaluated_key), |r| r.token);
    let has_limit = !matches!(fact.limit, StaticValue::Unknown);
    let single_item_limit = matches!(fact.limit, StaticValue::Known(1));
    let returns_raw =
        response.map_or_else(|| (tokens.returns_raw_query)(block_text), |r| r.returned);

    if handles_token {
        fact.pagination = if has_limit {
            DynamoPaginationState::SinglePageExplicit
        } else {
            DynamoPaginationState::ContinuationTokenHandled
        };
    } else if single_item_limit || returns_raw {
        fact.pagination = DynamoPaginationState::SinglePageExplicit;
    } else if response.map_or_else(|| has_any(block_text, tokens.items_tokens), |r| r.items) {
        fact.pagination = DynamoPaginationState::ContinuationTokenDropped;
    } else {
        fact.pagination = DynamoPaginationState::Unknown;
    }
}

fn classify_batch_and_retry(
    fact: &mut DynamoOperationFact,
    block_text: &str,
    bounded: bool,
    tokens: &ControlFlowTokens,
    direct_return: bool,
    response: Option<&Response>,
) {
    let refs_unprocessed = response.map_or_else(
        || has_any(block_text, tokens.unprocessed_keys),
        |r| r.unprocessed,
    );
    let returns_raw = direct_return
        || response.map_or_else(|| (tokens.returns_raw_batch)(block_text), |r| r.returned);

    if !fact.in_loop {
        fact.unprocessed = if returns_raw {
            DynamoBatchUnprocessedState::ReturnedToCaller
        } else if refs_unprocessed {
            DynamoBatchUnprocessedState::Unknown
        } else {
            DynamoBatchUnprocessedState::Discarded
        };
        return;
    }

    if returns_raw {
        fact.unprocessed = DynamoBatchUnprocessedState::ReturnedToCaller;
        return;
    }
    if !refs_unprocessed {
        fact.unprocessed = DynamoBatchUnprocessedState::Discarded;
        return;
    }

    // A dynamic retry input may be transformed through a helper. Without a
    // proven link, report uncertainty instead of asserting a full resend.
    if response.is_some_and(|r| r.request.is_some() && !r.subset) {
        fact.unprocessed = DynamoBatchUnprocessedState::Unknown;
        fact.retry = classify_loop_retry(block_text, bounded, tokens);
        return;
    }
    let retries_only_unprocessed = response.map_or_else(
        || has_any(block_text, tokens.retry_subset_tokens),
        |r| {
            r.subset
                || (fact.language == crate::facts::DynamoLanguage::Rust
                    && has_any(block_text, tokens.retry_subset_tokens))
        },
    );
    if retries_only_unprocessed {
        fact.unprocessed = DynamoBatchUnprocessedState::HandledOnlyUnprocessed;
        fact.retry = classify_loop_retry(block_text, bounded, tokens);
    } else {
        fact.unprocessed = DynamoBatchUnprocessedState::RetriedFullBatch;
        fact.retry = DynamoRetryState::RetryingFullBatch;
    }
}

fn classify_loop_retry(
    block_text: &str,
    bounded: bool,
    tokens: &ControlFlowTokens,
) -> DynamoRetryState {
    if !bounded {
        return DynamoRetryState::UnboundedLoop;
    }
    if has_any(block_text, tokens.backoff_tokens) {
        DynamoRetryState::BoundedWithBackoff
    } else {
        DynamoRetryState::BoundedImmediate
    }
}
