use super::literals::{ObjectEntry, StaticExpr};
use super::metadata::CommandKind;
use super::scope::CommandVarEntry;
use crate::facts::DynamoOpKind;
use rustc_hash::FxHashMap;
use std::collections::BTreeMap;

const SHARED_SCALAR_FIELDS: &[&str] = &[
    "TableName",
    "IndexName",
    "ConsistentRead",
    "KeyConditionExpression",
    "FilterExpression",
    "Limit",
];

fn prop_or_absent<'b>(expr: &'b StaticExpr, key: &str) -> Option<Option<&'b StaticExpr>> {
    let StaticExpr::Object { entries, .. } = expr else {
        return None;
    };
    for entry in entries.iter().rev() {
        match entry {
            ObjectEntry::DynamicSpread => return None,
            ObjectEntry::Prop(k, val) if k == key => return Some(Some(val)),
            ObjectEntry::Prop(_, _) => {}
        }
    }
    Some(None)
}

fn effective_attr_names(expr: &StaticExpr) -> Option<(BTreeMap<String, String>, bool)> {
    match expr {
        StaticExpr::Undefined => Some((BTreeMap::new(), false)),
        StaticExpr::Object { entries, .. } => {
            let mut map = BTreeMap::new();
            let mut uncertain = false;
            for entry in entries {
                match entry {
                    ObjectEntry::DynamicSpread => {
                        map.clear();
                        uncertain = true;
                    }
                    ObjectEntry::Prop(k, StaticExpr::Str(s)) => {
                        map.insert(k.clone(), s.clone());
                    }
                    ObjectEntry::Prop(k, _) => {
                        map.remove(k);
                        uncertain = true;
                    }
                }
            }
            Some((map, uncertain))
        }
        _ => None,
    }
}

fn merge_attr_names(va: &StaticExpr, vb: &StaticExpr) -> Option<StaticExpr> {
    let (ma, ua) = effective_attr_names(va)?;
    let (mb, ub) = effective_attr_names(vb)?;
    let has_diff = ua || ub || ma != mb;
    let mut entries = Vec::new();
    if has_diff {
        entries.push(ObjectEntry::DynamicSpread);
    }
    for (k, v) in ma {
        if mb.get(&k) == Some(&v) {
            entries.push(ObjectEntry::Prop(k, StaticExpr::Str(v)));
        }
    }
    Some(StaticExpr::Object {
        entries,
        has_spread: has_diff,
        pk_literal: None,
    })
}

fn merge_command_input(a: Option<&StaticExpr>, b: Option<&StaticExpr>) -> Option<StaticExpr> {
    let mut entries = vec![ObjectEntry::DynamicSpread];
    if let (Some(oa), Some(ob)) = (a, b) {
        for &key in SHARED_SCALAR_FIELDS {
            let value = match (prop_or_absent(oa, key), prop_or_absent(ob, key)) {
                (Some(Some(a)), Some(Some(b))) if a == b && !matches!(a, StaticExpr::Dynamic) => a,
                (Some(None), Some(None)) if key == "IndexName" => &StaticExpr::Undefined,
                (Some(a), Some(b))
                    if key == "ConsistentRead"
                        && [a, b].iter().all(|value| {
                            matches!(
                                value,
                                None | Some(StaticExpr::Undefined | StaticExpr::Bool(false))
                            )
                        }) =>
                {
                    &StaticExpr::Undefined
                }
                _ => continue,
            };
            entries.push(ObjectEntry::Prop(key.to_owned(), value.clone()));
        }
        match (
            prop_or_absent(oa, "ExpressionAttributeNames"),
            prop_or_absent(ob, "ExpressionAttributeNames"),
        ) {
            (Some(None), Some(None)) => {
                entries.push(ObjectEntry::Prop(
                    "ExpressionAttributeNames".to_owned(),
                    StaticExpr::Undefined,
                ));
            }
            (Some(Some(va)), Some(Some(vb))) => {
                if let Some(merged) = merge_attr_names(va, vb) {
                    entries.push(ObjectEntry::Prop(
                        "ExpressionAttributeNames".to_owned(),
                        merged,
                    ));
                }
            }
            _ => {}
        }
    }
    Some(StaticExpr::Object {
        entries,
        has_spread: true,
        pk_literal: None,
    })
}

fn is_scan_op(op: CommandKind) -> bool {
    matches!(
        op,
        CommandKind::Item(DynamoOpKind::Scan | DynamoOpKind::PaginateScan)
    )
}

pub(super) fn join_command_scopes(
    curr: &mut [FxHashMap<String, CommandVarEntry>],
    other: &[FxHashMap<String, CommandVarEntry>],
) {
    for (scope, other_scope) in curr.iter_mut().zip(other.iter()) {
        for (name, slot) in scope.iter_mut() {
            let Some(other_entries) = other_scope.get(name) else {
                retain_possible_scans(slot);
                continue;
            };
            if slot.is_empty() || other_entries.is_empty() {
                slot.retain(|(op, _)| is_scan_op(*op));
                for (op_b, in_b) in other_entries {
                    if is_scan_op(*op_b) && !slot.iter().any(|(op_a, _)| op_a == op_b) {
                        slot.push((*op_b, in_b.clone()));
                    }
                }
                retain_possible_scans(slot);
                continue;
            }
            merge_alternatives(slot, other_entries);
        }
        for (name, other_entries) in other_scope {
            if scope.contains_key(name) {
                continue;
            }
            let mut scans: CommandVarEntry = other_entries
                .iter()
                .filter(|(op, _)| is_scan_op(*op))
                .cloned()
                .collect();
            if !scans.is_empty() {
                scans.push((CommandKind::Missing, None));
                scope.insert(name.clone(), scans);
            }
        }
    }
}

// A scan survives a join for enforcement, but its presence on just one
// path cannot prove a later nullish fallback is unreachable.
fn retain_possible_scans(slot: &mut CommandVarEntry) {
    slot.retain(|(op, _)| is_scan_op(*op));
    if !slot.is_empty() {
        slot.push((CommandKind::Missing, None));
    }
}

pub(super) fn merge_alternatives(slot: &mut CommandVarEntry, other_entries: &CommandVarEntry) {
    for (op_b, in_b) in other_entries {
        if let Some((_, in_a)) = slot.iter_mut().find(|(op_a, _)| op_a == op_b) {
            if in_a != in_b {
                *in_a = merge_command_input(in_a.as_ref(), in_b.as_ref());
            }
        } else {
            slot.push((*op_b, in_b.clone()));
        }
    }
    slot.sort_by_key(|(op, _)| *op);
}
