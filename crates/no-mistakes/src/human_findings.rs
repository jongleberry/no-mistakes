use std::hash::Hash;

pub(crate) const SHOWN_LOCATIONS: usize = 10;

pub(crate) fn group_by<'a, T, K>(findings: &'a [T], key: impl Fn(&'a T) -> K) -> Vec<Vec<&'a T>>
where
    K: Eq + Hash,
{
    let mut groups: Vec<Vec<&'a T>> = Vec::new();
    let mut indexes: rustc_hash::FxHashMap<K, usize> = Default::default();
    for finding in findings {
        let key = key(finding);
        if let Some(index) = indexes.get(&key) {
            groups[*index].push(finding);
        } else {
            indexes.insert(key, groups.len());
            groups.push(vec![finding]);
        }
    }
    groups
}

pub(crate) fn without_location_prefix<'a>(file: &str, line: usize, message: &'a str) -> &'a str {
    let prefix = format!("{file}:{line}:");
    message
        .strip_prefix(&prefix)
        .map(|rest| rest.strip_prefix(' ').unwrap_or(rest))
        .unwrap_or(message)
}

pub(crate) fn locations_preview<T>(findings: &[&T], location: impl Fn(&T) -> String) -> String {
    let shown = findings
        .iter()
        .take(SHOWN_LOCATIONS)
        .map(|finding| location(finding))
        .collect::<Vec<_>>()
        .join(", ");
    let hidden = findings.len().saturating_sub(SHOWN_LOCATIONS);
    if hidden == 0 {
        shown
    } else {
        format!("{shown}, and {hidden} more")
    }
}

pub(crate) fn outcome_summary(
    label: &str,
    failed: bool,
    blocking: usize,
    advisories: usize,
) -> String {
    let outcome = if failed { "failed" } else { "passed" };
    format!(
        "{label} {outcome}: {blocking} {}, {advisories} {}",
        noun(blocking, "blocking finding", "blocking findings"),
        noun(advisories, "advisory", "advisories")
    )
}

fn noun<'a>(count: usize, singular: &'a str, plural: &'a str) -> &'a str {
    if count == 1 {
        singular
    } else {
        plural
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
