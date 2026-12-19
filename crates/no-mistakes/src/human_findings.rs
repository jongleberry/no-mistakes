use std::hash::Hash;

pub(crate) const SHOWN_LOCATIONS: usize = 10;

#[derive(Clone, Copy)]
pub(crate) enum FullListPointer {
    CheckJson,
    QueuesCheckJson,
    PostgresLockInventory,
}

impl FullListPointer {
    fn text(self) -> &'static str {
        match self {
            Self::CheckJson => "see all with `no-mistakes check --format json`",
            Self::QueuesCheckJson => "see all with `no-mistakes queues check --format json`",
            Self::PostgresLockInventory => {
                "see all with `no-mistakes check --format json`; for all lock sites including baselined entries, use `no-mistakes postgres lock-inventory`"
            }
        }
    }
}

pub(crate) fn check_full_list_pointer(rule: &str) -> FullListPointer {
    if rule.starts_with("postgres-lock-") {
        FullListPointer::PostgresLockInventory
    } else {
        FullListPointer::CheckJson
    }
}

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

pub(crate) struct MessageWithoutLocation<'a> {
    pub text: &'a str,
    pub column: Option<usize>,
}

pub(crate) fn without_location_prefix<'a>(
    file: &str,
    line: usize,
    message: &'a str,
) -> MessageWithoutLocation<'a> {
    let prefix = format!("{file}:{line}:");
    let Some(rest) = message.strip_prefix(&prefix) else {
        return MessageWithoutLocation {
            text: message,
            column: None,
        };
    };
    if let Some((column, text)) = column_prefix(rest) {
        return MessageWithoutLocation {
            text,
            column: Some(column),
        };
    }
    MessageWithoutLocation {
        text: rest.strip_prefix(' ').unwrap_or(rest),
        column: None,
    }
}

fn column_prefix(rest: &str) -> Option<(usize, &str)> {
    let digits = rest
        .bytes()
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    if digits == 0 {
        return None;
    }
    let column = rest[..digits].parse().ok()?;
    let text = rest[digits..].strip_prefix(':')?;
    Some((column, text.strip_prefix(' ').unwrap_or(text)))
}

pub(crate) fn locations_preview<T>(
    findings: &[&T],
    location: impl Fn(&T) -> String,
    full_list: FullListPointer,
) -> String {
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
        format!("{shown}, and {hidden} more; {}", full_list.text())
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
