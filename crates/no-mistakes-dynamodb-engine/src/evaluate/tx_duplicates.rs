use crate::facts::{DynamoOperationFact, DynamoTransactionTarget};
use crate::schema::DynamoSchema;
use std::collections::HashMap;

fn resolved_target_key<'a>(
    target: &'a DynamoTransactionTarget,
    schema: Option<&DynamoSchema>,
) -> Option<(&'a str, String)> {
    let tbl = target.table.known()?.as_str();
    if let Some(table_schema) = schema.and_then(|s| s.tables.get(tbl)) {
        let pk = target.attributes.get(&table_schema.partition_key)?;
        let key = if let Some(sk_name) = &table_schema.sort_key {
            let sk = target.attributes.get(sk_name)?;
            serde_json::to_string(&(pk, sk)).ok()?
        } else {
            pk.clone()
        };
        return Some((tbl, key));
    }
    if target.is_item {
        return None;
    }
    target.key_fingerprint.known().map(|fp| (tbl, fp.clone()))
}

fn collect_duplicates<'a>(
    targets: &'a [DynamoTransactionTarget],
    schema: Option<&DynamoSchema>,
) -> Vec<(&'a str, usize, usize)> {
    let mut seen: HashMap<(&'a str, String), usize> = HashMap::new();
    let mut dups = Vec::new();
    for target in targets {
        let Some((tbl, key)) = resolved_target_key(target, schema) else {
            continue;
        };
        if let Some(&first_line) = seen.get(&(tbl, key.clone())) {
            dups.push((tbl, target.line, first_line));
        } else {
            seen.insert((tbl, key), target.line);
        }
    }
    dups
}

pub(super) fn check_tx_duplicates(
    fact: &DynamoOperationFact,
    schema: Option<&DynamoSchema>,
    emit: &mut impl FnMut(&str, usize, String),
) {
    if fact.transaction_target_branches.is_empty() {
        for (tbl, line, first_line) in collect_duplicates(&fact.transaction_targets, schema) {
            emit(
                "duplicate-transaction-target",
                line,
                format!(
                    "Duplicate target on table `{tbl}` within one DynamoDB transaction (first seen on line {first_line})."
                ),
            );
        }
        return;
    }
    if fact.transaction_branches_truncated {
        return;
    }

    let branch_dups: Vec<_> = fact
        .transaction_target_branches
        .iter()
        .map(|branch| collect_duplicates(branch, schema))
        .collect();
    if branch_dups.iter().all(|dups| !dups.is_empty()) {
        for (tbl, line, first_line) in &branch_dups[0] {
            emit(
                "duplicate-transaction-target",
                *line,
                format!(
                    "Duplicate target on table `{tbl}` within one DynamoDB transaction (first seen on line {first_line})."
                ),
            );
        }
    }
}
