//! What a constant holds after two paths meet.

use super::literals::{ConstBindings, ObjectEntry, StaticExpr};

pub(super) fn join_consts(consts: &mut ConstBindings, other: &ConstBindings) {
    consts.retain(|name, value| {
        other
            .get(name)
            .is_some_and(|other| join_value(value, other))
    });
}

/// Returns false when nothing about the joined value is known.
fn join_value(value: &mut StaticExpr, other: &StaticExpr) -> bool {
    if value == other {
        return true;
    }
    let (
        StaticExpr::Object {
            entries,
            has_spread,
            pk_literal,
        },
        StaticExpr::Object {
            entries: other_entries,
            ..
        },
    ) = (value, other)
    else {
        return false;
    };
    // Each write appends an entry, so the paths agree up to the branch.
    let shared = entries
        .iter()
        .zip(other_entries)
        .take_while(|(a, b)| a == b)
        .count();
    let mut alternatives = into_alternatives(entries.split_off(shared));
    for alternative in into_alternatives(other_entries[shared..].to_vec()) {
        if !alternatives.contains(&alternative) {
            alternatives.push(alternative);
        }
    }
    entries.push(ObjectEntry::Choice(alternatives));
    *has_spread = true;
    *pk_literal = None;
    true
}

// Joining many paths, as a long switch does, stays one flat list.
fn into_alternatives(mut entries: Vec<ObjectEntry>) -> Vec<Vec<ObjectEntry>> {
    match entries.pop() {
        Some(ObjectEntry::Choice(alternatives)) if entries.is_empty() => alternatives,
        last => {
            entries.extend(last);
            vec![entries]
        }
    }
}
