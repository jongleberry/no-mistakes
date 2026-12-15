use super::options::{table_covered, DynamodbAccessSafetyOptions};
use crate::facts::{DynamoOpKind, DynamoOperationFact, StaticValue};
use crate::key_condition::{check_key_condition, has_unresolved_name_alias};
use crate::schema::{DynamoIndexKind, DynamoSchema};
use globset::GlobMatcher;

pub(super) fn check_schema_constraints(
    fact: &DynamoOperationFact,
    schema: &DynamoSchema,
    table: &str,
    emit: &mut impl FnMut(&str, usize, String),
) {
    if !schema.tables.contains_key(table) {
        return;
    }
    if let StaticValue::Known(index_name) = &fact.index_name {
        match schema.resolve_index(table, index_name) {
            None => emit(
                "invalid-index",
                fact.line,
                format!("Index `{index_name}` is not declared on DynamoDB table `{table}`."),
            ),
            Some((DynamoIndexKind::Gsi, _)) if fact.consistent_read == StaticValue::Known(true) => {
                emit(
                    "gsi-strong-read",
                    fact.line,
                    format!(
                        "ConsistentRead cannot be enabled on Global Secondary Index `{index_name}` of table `{table}`."
                    ),
                );
            }
            Some(_) => {}
        }
    }
    if matches!(
        fact.operation,
        DynamoOpKind::Query | DynamoOpKind::PaginateQuery
    ) {
        if let StaticValue::Known(kce) = &fact.key_condition_expression {
            let index_arg = if fact.index_name_uncertain {
                None
            } else if !fact.index_name_specified {
                Some(None)
            } else {
                fact.index_name.known().map(|s| Some(s.as_str()))
            };
            if let Some(idx_name) = index_arg {
                if !(fact.expression_attribute_names_uncertain
                    && has_unresolved_name_alias(kce, &fact.expression_attribute_names))
                {
                    if let Some((pk, sk)) = schema.resolve_key_pair(table, idx_name) {
                        let res =
                            check_key_condition(kce, &fact.expression_attribute_names, pk, sk);
                        if !res.valid {
                            emit(
                                "invalid-key-condition",
                                fact.line,
                                res.reason.unwrap_or_else(|| {
                                    "Invalid KeyConditionExpression.".to_owned()
                                }),
                            );
                        }
                    }
                }
            }
        }
    }
}

pub(super) fn check_item_policies(
    fact: &DynamoOperationFact,
    schema: Option<&DynamoSchema>,
    options: &DynamodbAccessSafetyOptions,
    emit: &mut impl FnMut(&str, usize, String),
) {
    let StaticValue::Known(attrs) = &fact.written_attributes else {
        return;
    };
    let Some(table) = fact.table.known() else {
        return;
    };
    if let Some(tk) = &options.tenant_key {
        if (fact.operation.is_write() || fact.operation.is_single_keyed())
            && table_covered(table, &tk.tables, &tk.exclude_tables)
        {
            let is_key_only = matches!(
                fact.operation,
                DynamoOpKind::GetItem | DynamoOpKind::DeleteItem | DynamoOpKind::UpdateItem
            );
            let is_proven_non_key = schema.and_then(|s| s.tables.get(table)).is_some_and(|t| {
                t.partition_key != tk.attribute
                    && t.sort_key.as_deref() != Some(tk.attribute.as_str())
            });
            let check_omission = !is_key_only || !is_proven_non_key;
            if !attrs.contains(&tk.attribute) {
                if check_omission {
                    emit(
                        "missing-tenant-key",
                        fact.line,
                        format!(
                            "DynamoDB item/key on table `{table}` omits required tenant key attribute `{}`.",
                            tk.attribute
                        ),
                    );
                }
            } else if let (Some(prefix), Some(lit)) = (
                &tk.required_prefix,
                fact.written_string_attributes.get(&tk.attribute),
            ) {
                if !lit.starts_with(prefix) {
                    emit(
                        "missing-tenant-key",
                        fact.line,
                        format!(
                            "DynamoDB tenant key `{}` = `{lit}` on table `{table}` must start with tenant prefix `{prefix}`.",
                            tk.attribute
                        ),
                    );
                }
            }
        }
    }
    if let Some(ttl) = &options.ttl {
        if matches!(fact.operation, DynamoOpKind::PutItem)
            && table_covered(table, &ttl.tables, &ttl.exclude_tables)
            && !attrs.contains(&ttl.attribute)
        {
            emit(
                "missing-ttl",
                fact.line,
                format!(
                    "DynamoDB PutItem on table `{table}` omits configured TTL attribute `{}`.",
                    ttl.attribute
                ),
            );
        }
    }
}

fn find_allow_entry(
    file: &str,
    table: Option<&str>,
    options: &DynamodbAccessSafetyOptions,
    allow_globs: &[Option<GlobMatcher>],
) -> Option<usize> {
    for (idx, entry) in options.allow_scans.iter().enumerate() {
        if let Some(expected_file) = &entry.file {
            if file != *expected_file {
                continue;
            }
        }
        if let Some(matcher) = &allow_globs[idx] {
            if !matcher.is_match(file) {
                continue;
            }
        }
        if let Some(expected_table) = &entry.table {
            if table != Some(expected_table.as_str()) {
                continue;
            }
        }
        return Some(idx);
    }
    None
}

pub(super) fn match_allow_scans(
    fact: &DynamoOperationFact,
    options: &DynamodbAccessSafetyOptions,
    allow_globs: &[Option<GlobMatcher>],
) -> Option<Vec<usize>> {
    if fact.table.known().is_none() && !fact.possible_tables.is_empty() {
        let mut matched = Vec::with_capacity(fact.possible_tables.len());
        for table in &fact.possible_tables {
            matched.push(find_allow_entry(
                &fact.file,
                Some(table.as_str()),
                options,
                allow_globs,
            )?);
        }
        return Some(matched);
    }
    find_allow_entry(
        &fact.file,
        fact.table.known().map(String::as_str),
        options,
        allow_globs,
    )
    .map(|idx| vec![idx])
}
