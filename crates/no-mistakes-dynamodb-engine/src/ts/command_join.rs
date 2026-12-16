use super::metadata::CommandKind;
use super::scope::CommandVarEntry;
use crate::facts::DynamoOpKind;
use rustc_hash::FxHashMap;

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
    // Keep fields from the same path together. Two Query inputs can
    // target different indexes even when every other property agrees.
    for alternative in other_entries {
        if !slot.contains(alternative) {
            slot.push(alternative.clone());
        }
    }
    slot.sort_by_key(|(op, _)| *op);
}
