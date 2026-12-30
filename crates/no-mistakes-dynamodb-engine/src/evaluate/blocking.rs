use super::options::DynamodbAccessSafetyOptions;
use super::policies::{check_item_policies, check_schema_constraints, match_allow_scans};
use super::tx_duplicates::check_tx_duplicates;
use crate::facts::{
    DynamoBatchUnprocessedState, DynamoOpKind, DynamoOperationFact, DynamoPaginationState,
    DynamoRetryState, StaticValue,
};
use crate::schema::DynamoSchema;
use globset::GlobMatcher;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;

pub(super) fn check_blocking(
    rule_id: &str,
    fact: &DynamoOperationFact,
    schema: Option<&DynamoSchema>,
    options: &DynamodbAccessSafetyOptions,
    allow_globs: &[Option<GlobMatcher>],
    used_allows: &mut BTreeSet<usize>,
    findings: &mut Vec<RuleFinding>,
) {
    let mut emit = |target: &str, line: usize, message: String| {
        findings.push(RuleFinding {
            rule: rule_id.to_owned(),
            file: fact.file.clone(),
            line,
            message,
            import: None,
            target: Some(target.to_owned()),
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        });
    };

    if matches!(
        fact.operation,
        DynamoOpKind::Scan | DynamoOpKind::PaginateScan
    ) {
        if let Some(indices) = match_allow_scans(fact, options, allow_globs) {
            used_allows.extend(indices);
        } else {
            emit(
                "scan",
                fact.line,
                "Avoid DynamoDB Scan in application code; use Query with an indexed key condition or add a scoped allowScans exception.".to_owned(),
            );
        }
    }

    if fact.pagination == DynamoPaginationState::UnboundedPaginator {
        emit(
            "unbounded-paginator",
            fact.line,
            "Unbounded DynamoDB pagination loop/collection; cap page count or apply an explicit page Limit and return the continuation token.".to_owned(),
        );
    } else if fact.pagination == DynamoPaginationState::ContinuationTokenDropped {
        emit(
            "dropped-continuation-token",
            fact.line,
            "DynamoDB Query/Scan reads Items while dropping LastEvaluatedKey without an explicit single-page contract; return LastEvaluatedKey with the items. Use Limit: 1 only for a single-item lookup.".to_owned(),
        );
    }

    if let (Some(schema), StaticValue::Known(table)) = (schema, &fact.table) {
        check_schema_constraints(fact, schema, table, &mut emit);
    }

    check_batch_and_retry(fact, options, &mut emit);
    check_tx_duplicates(fact, schema, &mut emit);
    check_item_policies(fact, schema, options, &mut emit);
}

fn check_batch_and_retry(
    fact: &DynamoOperationFact,
    options: &DynamodbAccessSafetyOptions,
    emit: &mut impl FnMut(&str, usize, String),
) {
    let observed_batch = match fact.batch_size {
        StaticValue::Known(size) => Some((size, false)),
        StaticValue::Unknown => fact.batch_min_size.map(|size| (size, true)),
    };
    if let Some((size, is_min)) = observed_batch {
        let limit = match fact.operation {
            DynamoOpKind::BatchGetItem => Some(("BatchGetItem", options.max_batch_get_items)),
            DynamoOpKind::BatchWriteItem => Some(("BatchWriteItem", options.max_batch_write_items)),
            DynamoOpKind::TransactWriteItems | DynamoOpKind::TransactGetItems => {
                Some(("TransactItems", options.max_transact_items))
            }
            _ => None,
        };
        if let Some((kind, max)) = limit {
            if size > max {
                let bound = if is_min { "at least " } else { "" };
                emit(
                    "oversized-batch",
                    fact.line,
                    format!(
                        "{kind} request contains {bound}{size} items, exceeding the DynamoDB limit of {max}."
                    ),
                );
            }
        }
    }

    let native_batch = matches!(
        fact.language,
        crate::facts::DynamoLanguage::Go | crate::facts::DynamoLanguage::Python
    ) && fact.retry == DynamoRetryState::Unknown;
    match fact.retry_exhaustion.unwrap_or(fact.unprocessed) {
        DynamoBatchUnprocessedState::Discarded if fact.unproven_counted_retry => emit(
            "discarded-unprocessed-items",
            fact.line,
            "Cannot verify that the counted loop retries UnprocessedKeys/UnprocessedItems after its update; return the leftovers or retry only those entries in a bounded backoff loop.".to_owned(),
        ),
        DynamoBatchUnprocessedState::Discarded => emit(
            "discarded-unprocessed-items",
            fact.line,
            "Batch DynamoDB response ignores UnprocessedKeys/UnprocessedItems; return them or retry only unprocessed entries in a bounded backoff loop.".to_owned(),
        ),
        DynamoBatchUnprocessedState::HandledOnlyUnprocessed if native_batch => emit(
            "unproven-retry-bound",
            fact.line,
            "Cannot prove the retry limit. Use a counted loop with a literal or same-file constant bound.".to_owned(),
        ),
        DynamoBatchUnprocessedState::Unknown if fact.unproven_delay => emit(
            "unproven-batch-handling",
            fact.line,
            "Cannot prove the retry delay is positive. Use a positive literal or same-file constant as the base delay, including on the first attempt.".to_owned(),
        ),
        DynamoBatchUnprocessedState::Unknown if native_batch || fact.retry_exhaustion.is_some() => emit(
            "unproven-batch-handling",
            fact.line,
            "Cannot verify how this batch handles UnprocessedKeys/UnprocessedItems. Return or check the remaining entries, or retry only that subset with bounded backoff.".to_owned(),
        ),
        DynamoBatchUnprocessedState::Unknown if fact.retry == DynamoRetryState::Unknown => emit(
            "unbounded-retry-loop",
            fact.line,
            "Cannot prove this DynamoDB batch loop retries only UnprocessedKeys/UnprocessedItems on every continuing path.".to_owned(),
        ),
        DynamoBatchUnprocessedState::RetriedFullBatch => emit(
            "unbounded-retry-loop",
            fact.line,
            "Batch retry loop re-sends the full batch instead of retrying only UnprocessedKeys/UnprocessedItems.".to_owned(),
        ),
        _ => {}
    }

    if fact.retry == DynamoRetryState::UnboundedLoop {
        emit(
            "unbounded-retry-loop",
            fact.line,
            "DynamoDB retry loop has no static upper bound; add a max retry limit and backoff delay.".to_owned(),
        );
    }
}
