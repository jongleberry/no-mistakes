mod parse;

use parse::{parse_clause_attr_and_op, split_top_level_and, KeyOp};
use std::collections::{BTreeMap, BTreeSet};

/// Result of validating a DynamoDB `KeyConditionExpression` against a key schema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyConditionCheck {
    pub valid: bool,
    pub has_sort_key_condition: bool,
    pub reason: Option<String>,
}

/// Validate a DynamoDB `KeyConditionExpression` against `(partition_key, sort_key)`.
pub fn check_key_condition(
    expression: &str,
    attribute_names: &BTreeMap<String, String>,
    partition_key: &str,
    sort_key: Option<&str>,
) -> KeyConditionCheck {
    check_key_condition_with_uncertainty(
        expression,
        attribute_names,
        false,
        partition_key,
        sort_key,
    )
}

/// Validate `KeyConditionExpression`, preserving errors on known clauses when aliases are uncertain.
pub fn check_key_condition_with_uncertainty(
    expression: &str,
    attribute_names: &BTreeMap<String, String>,
    names_uncertain: bool,
    partition_key: &str,
    sort_key: Option<&str>,
) -> KeyConditionCheck {
    let clauses = split_top_level_and(expression);
    let clause_count = clauses.len();
    if clause_count == 0 {
        return invalid("KeyConditionExpression is empty".to_owned());
    }
    if clause_count > 2 {
        return invalid(format!(
            "KeyConditionExpression has {clause_count} AND clauses; at most partition key and sort key are allowed"
        ));
    }

    let mut seen_pk = false;
    let mut has_sort_key = false;
    let mut unknown_eq = 0usize;
    let mut unknown_range = 0usize;
    let mut seen_unknown_alias: Option<String> = None;
    for clause in clauses {
        let Some((attr, op, raw_unresolved)) = parse_clause_attr_and_op(clause, attribute_names)
        else {
            return invalid(format!(
                "KeyConditionExpression clause `{}` is not a valid key condition",
                clause.trim()
            ));
        };
        if names_uncertain && raw_unresolved {
            if seen_unknown_alias.as_deref() == Some(attr.as_str()) {
                return invalid(format!("attribute alias `{attr}` appears multiple times"));
            }
            seen_unknown_alias = Some(attr);
            if op == KeyOp::Eq {
                unknown_eq += 1;
            } else {
                if sort_key.is_none() {
                    return invalid(format!(
                        "KeyConditionExpression uses range condition without a declared sort key on `{partition_key}`"
                    ));
                }
                if has_sort_key || unknown_range > 0 {
                    return invalid(
                        "KeyConditionExpression has multiple sort-key range conditions".to_owned(),
                    );
                }
                unknown_range += 1;
            }
            continue;
        }
        if attr == partition_key {
            if seen_pk {
                return invalid(format!(
                    "partition key `{partition_key}` appears multiple times"
                ));
            }
            if op != KeyOp::Eq {
                return invalid(format!(
                    "partition key `{partition_key}` must use `=` equality in KeyConditionExpression"
                ));
            }
            seen_pk = true;
        } else if Some(attr.as_str()) == sort_key {
            if has_sort_key || unknown_range > 0 {
                return invalid(format!("sort key `{attr}` appears multiple times"));
            }
            has_sort_key = true;
        } else {
            let expected = match sort_key {
                Some(sk) => format!("`{partition_key}` or `{sk}`"),
                None => format!("`{partition_key}` (no sort key declared)"),
            };
            return invalid(format!(
                "KeyConditionExpression references `{attr}`, expected {expected}"
            ));
        }
    }

    if sort_key.is_none() && clause_count > 1 {
        return invalid(format!(
            "KeyConditionExpression has {clause_count} clauses, expected `{partition_key}` (no sort key declared)"
        ));
    }
    if !seen_pk && unknown_eq == 0 {
        return invalid(format!(
            "KeyConditionExpression must include an `=` condition on partition key `{partition_key}`"
        ));
    }

    KeyConditionCheck {
        valid: true,
        has_sort_key_condition: has_sort_key
            || unknown_range > 0
            || (clause_count == 2 && sort_key.is_some()),
        reason: None,
    }
}

fn invalid(reason: String) -> KeyConditionCheck {
    KeyConditionCheck {
        valid: false,
        has_sort_key_condition: false,
        reason: Some(reason),
    }
}

/// Only referenced aliases depend on a dynamic name map. A later literal
/// entry can still prove an individual mapping after a spread.
pub(crate) fn has_unresolved_alias(expression: &str, names: &BTreeMap<String, String>) -> bool {
    split_top_level_and(expression).into_iter().any(|clause| {
        parse_clause_attr_and_op(clause, names).is_some_and(|(_, _, unknown)| unknown)
    })
}

/// Return the number of top-level `AND`-separated clauses in a `KeyConditionExpression`.
pub(crate) fn top_level_clause_count(expression: &str) -> usize {
    split_top_level_and(expression).len()
}

/// Extract attribute names referenced in an expression when unambiguous.
pub fn referenced_attributes(
    expression: &str,
    attribute_names: &BTreeMap<String, String>,
) -> BTreeSet<String> {
    split_top_level_and(expression)
        .into_iter()
        .filter_map(|clause| parse_clause_attr_and_op(clause, attribute_names).map(|(a, _, _)| a))
        .collect()
}
