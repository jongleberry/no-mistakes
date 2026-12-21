use super::options::DynamodbAccessSafetyOptions;
use crate::facts::{
    DynamoOpKind, DynamoOperationFact, DynamoPaginationState, DynamoRetryState, StaticValue,
};
use crate::key_condition::{check_key_condition_with_uncertainty, top_level_clause_count};
use crate::schema::DynamoSchema;
use no_mistakes_rule_kernel::finding::RuleFinding;

const DEFAULT_HOT_KEY_LITERALS: &[&str] =
    &["GLOBAL", "ALL", "DEFAULT", "SINGLETON", "STATIC", "HOT"];

pub(super) fn check_warnings(
    rule_id: &str,
    fact: &DynamoOperationFact,
    schema: Option<&DynamoSchema>,
    options: &DynamodbAccessSafetyOptions,
    warnings_out: &mut Vec<RuleFinding>,
) {
    let mut emit = |target: &str, message: String| {
        warnings_out.push(RuleFinding {
            rule: rule_id.to_owned(),
            file: fact.file.clone(),
            line: fact.line,
            message,
            import: None,
            target: Some(target.to_owned()),
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        });
    };

    let is_paginated_query = fact.operation == DynamoOpKind::Query
        && matches!(
            fact.pagination,
            DynamoPaginationState::BoundedLoop | DynamoPaginationState::ContinuationTokenHandled
        );
    if fact.in_loop
        && !fact.loop_iteration_uncertain
        && fact.retry == DynamoRetryState::None
        && !is_paginated_query
        && matches!(fact.operation, DynamoOpKind::GetItem | DynamoOpKind::Query)
    {
        emit(
            "per-row-read",
            "DynamoDB read (GetItem/Query) executed inside a loop; consider BatchGetItem or a single range Query.".to_owned(),
        );
    }

    if fact.post_read_filter {
        emit(
            "post-read-filtering",
            "Query/Scan results are filtered in application code after retrieval; push selectivity into KeyConditionExpression or a secondary index.".to_owned(),
        );
    } else if matches!(
        fact.operation,
        DynamoOpKind::Query | DynamoOpKind::PaginateQuery
    ) && (matches!(fact.filter_expression, StaticValue::Known(_))
        || fact.filter_expression_present)
    {
        let index_arg = if fact.index_name_uncertain {
            None
        } else if !fact.index_name_specified {
            Some(None)
        } else {
            fact.index_name.known().map(|s| Some(s.as_str()))
        };
        let lacks_sort_key = match (
            schema,
            fact.table.known(),
            fact.key_condition_expression.known(),
            index_arg,
        ) {
            (Some(s), Some(tbl), Some(kce), Some(idx)) => {
                s.resolve_key_pair(tbl, idx).is_some_and(|(pk, sk)| {
                    !check_key_condition_with_uncertainty(
                        kce,
                        &fact.expression_attribute_names,
                        fact.expression_attribute_names_uncertain,
                        pk,
                        sk,
                    )
                    .has_sort_key_condition
                })
            }
            (_, _, Some(kce), _) => top_level_clause_count(kce) < 2,
            _ => false,
        };
        if lacks_sort_key {
            emit(
                "post-read-filtering",
                "Query uses FilterExpression without a narrowing sort-key condition; DynamoDB charges RCU for scanned items before filtering.".to_owned(),
            );
        }
    }

    if fact.retry == DynamoRetryState::BoundedImmediate {
        emit(
            "immediate-retry",
            "Bounded DynamoDB retry loop has no backoff/jitter delay; add exponential backoff between retries.".to_owned(),
        );
    }

    if let Some(pk) = &fact.partition_key_literal {
        let upper = pk.to_ascii_uppercase();
        let is_named_hot = DEFAULT_HOT_KEY_LITERALS.contains(&upper.as_str())
            || options.hot_key_literals.iter().any(|h| h == pk);
        if is_named_hot || fact.operation.is_write() {
            emit(
                "potential-hot-key",
                format!(
                    "Partition key uses constant literal `{pk}`; concentrated traffic on one partition key can cause throttling."
                ),
            );
        }
    }
}
