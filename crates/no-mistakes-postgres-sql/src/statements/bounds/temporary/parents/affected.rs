use super::{relation_key, Parents};

pub(super) fn affected(
    parents: &Parents,
    parent: &str,
    changes: &std::collections::BTreeSet<(String, Option<String>)>,
) -> bool {
    if changes.is_empty() {
        return false;
    }
    let mut work = vec![parent];
    let mut seen = std::collections::BTreeSet::new();
    while let Some(name) = work.pop() {
        if !seen.insert(name) {
            continue;
        }
        let (table, schema) = relation_key(name);
        if changes.iter().any(|(target, owner)| {
            target == &table
                && owner
                    .as_ref()
                    .zip(schema.as_ref())
                    .is_none_or(|(a, b)| a == b)
        }) {
            return true;
        }
        work.extend(parents.get(name).into_iter().flatten().map(String::as_str));
    }
    false
}
