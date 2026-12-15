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
    let clauses = split_top_level_and(expression);
    if clauses.is_empty() {
        return invalid("KeyConditionExpression is empty".to_owned());
    }
    if clauses.len() > 2 {
        return invalid(format!(
            "KeyConditionExpression has {} AND clauses; at most partition key and sort key are allowed",
            clauses.len()
        ));
    }

    let mut seen_pk = false;
    let mut seen_sk = false;
    for clause in clauses {
        let Some((attr, op)) = parse_clause_attr_and_op(clause, attribute_names) else {
            return invalid(format!(
                "KeyConditionExpression clause `{}` is not a valid key condition",
                clause.trim()
            ));
        };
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
            if seen_sk {
                return invalid(format!("sort key `{attr}` appears multiple times"));
            }
            seen_sk = true;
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

    if !seen_pk {
        return invalid(format!(
            "KeyConditionExpression must include an `=` condition on partition key `{partition_key}`"
        ));
    }

    KeyConditionCheck {
        valid: true,
        has_sort_key_condition: seen_sk,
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

/// Extract attribute names referenced in an expression when unambiguous.
pub fn referenced_attributes(
    expression: &str,
    attribute_names: &BTreeMap<String, String>,
) -> BTreeSet<String> {
    split_top_level_and(expression)
        .into_iter()
        .filter_map(|clause| parse_clause_attr_and_op(clause, attribute_names).map(|(a, _)| a))
        .collect()
}

/// Return true if `expression` uses an attribute-name placeholder (`#alias`) absent from `names`.
pub fn has_unresolved_name_alias(expression: &str, names: &BTreeMap<String, String>) -> bool {
    let bytes = expression.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'#' {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            if i > start + 1 && !names.contains_key(&expression[start..i]) {
                return true;
            }
        } else {
            i += 1;
        }
    }
    false
}
