use crate::facts::{
    DynamoBatchUnprocessedState, DynamoOpKind, DynamoOperationFact, DynamoPaginationState,
    DynamoRetryState, StaticValue,
};

pub(crate) struct ControlFlowTokens {
    pub cursor_header: &'static [&'static str],
    pub cursor_block_pair: (&'static str, &'static str),
    pub evaluated_key: &'static str,
    pub page_caps: &'static [&'static str],
    pub items_tokens: &'static [&'static str],
    pub unprocessed_keys: &'static [&'static str],
    pub retry_subset_tokens: &'static [&'static str],
    pub retry_triggers: &'static [&'static str],
    pub retry_caps: &'static [&'static str],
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
    skip_pagination: bool,
    direct_return: bool,
) {
    if !skip_pagination && matches!(fact.operation, DynamoOpKind::Query | DynamoOpKind::Scan) {
        classify_query_or_scan(fact, block_text, loop_header_text, tokens);
    }

    if matches!(
        fact.operation,
        DynamoOpKind::BatchGetItem | DynamoOpKind::BatchWriteItem
    ) {
        classify_batch_and_retry(fact, block_text, loop_header_text, tokens, direct_return);
    } else if fact.in_loop && has_any(block_text, tokens.retry_triggers) {
        fact.retry = classify_loop_retry(block_text, loop_header_text, tokens);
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
) {
    let in_cursor_loop = loop_header_text.is_some_and(|hdr| has_any(hdr, tokens.cursor_header))
        || (fact.in_loop
            && block_text.contains(tokens.cursor_block_pair.0)
            && block_text.contains(tokens.cursor_block_pair.1));

    if in_cursor_loop {
        let bounded = has_any(block_text, tokens.page_caps)
            || loop_header_text.is_some_and(|h| has_any(h, tokens.page_caps));
        fact.pagination = if bounded {
            DynamoPaginationState::BoundedLoop
        } else {
            DynamoPaginationState::UnboundedPaginator
        };
        return;
    }

    let handles_token = block_text.contains(tokens.evaluated_key);
    let has_limit = !matches!(fact.limit, StaticValue::Unknown);
    let single_item_limit = matches!(fact.limit, StaticValue::Known(1));
    let returns_raw = (tokens.returns_raw_query)(block_text);

    if handles_token {
        fact.pagination = if has_limit {
            DynamoPaginationState::SinglePageExplicit
        } else {
            DynamoPaginationState::ContinuationTokenHandled
        };
    } else if single_item_limit || returns_raw {
        fact.pagination = DynamoPaginationState::SinglePageExplicit;
    } else if has_any(block_text, tokens.items_tokens) {
        fact.pagination = DynamoPaginationState::ContinuationTokenDropped;
    } else {
        fact.pagination = DynamoPaginationState::Unknown;
    }
}

fn classify_batch_and_retry(
    fact: &mut DynamoOperationFact,
    block_text: &str,
    loop_header_text: Option<&str>,
    tokens: &ControlFlowTokens,
    direct_return: bool,
) {
    let refs_unprocessed = has_any(block_text, tokens.unprocessed_keys);
    let returns_raw = direct_return || (tokens.returns_raw_batch)(block_text);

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

    if !refs_unprocessed && !returns_raw {
        fact.unprocessed = DynamoBatchUnprocessedState::Discarded;
        return;
    }

    let retries_only_unprocessed =
        refs_unprocessed && has_any(block_text, tokens.retry_subset_tokens);
    if retries_only_unprocessed {
        fact.unprocessed = DynamoBatchUnprocessedState::HandledOnlyUnprocessed;
        fact.retry = classify_loop_retry(block_text, loop_header_text, tokens);
    } else {
        fact.unprocessed = DynamoBatchUnprocessedState::RetriedFullBatch;
        fact.retry = DynamoRetryState::RetryingFullBatch;
    }
}

fn classify_loop_retry(
    block_text: &str,
    loop_header_text: Option<&str>,
    tokens: &ControlFlowTokens,
) -> DynamoRetryState {
    let bounded = has_any(block_text, tokens.retry_caps)
        || loop_header_text.is_some_and(|h| has_any(h, tokens.retry_caps));
    if !bounded {
        return DynamoRetryState::UnboundedLoop;
    }
    if has_any(block_text, tokens.backoff_tokens) {
        DynamoRetryState::BoundedWithBackoff
    } else {
        DynamoRetryState::BoundedImmediate
    }
}
