use std::hash::Hash;

pub(crate) const SHOWN_LOCATIONS: usize = 10;

#[derive(Clone, Copy)]
pub(crate) enum FullListPointer {
    CheckJson,
    QueuesCheckJson,
    PostgresLockInventory,
}

impl FullListPointer {
    fn inventory_text(self) -> Option<&'static str> {
        match self {
            Self::CheckJson | Self::QueuesCheckJson => None,
            Self::PostgresLockInventory => Some(
                "see lock sites in the configured inventory scope, including baselined entries, with `no-mistakes postgres lock-inventory`",
            ),
        }
    }
}

pub(crate) fn check_full_list_pointer(
    rule: &str,
    postgres_lock_inventory_configured_once: bool,
) -> FullListPointer {
    if rule.starts_with("postgres-lock-") && postgres_lock_inventory_configured_once {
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
        let command = json_command(std::env::args_os().skip(1));
        let mut pointer = format!("see all with {command}");
        if let Some(inventory) = full_list.inventory_text() {
            pointer.push_str("; ");
            pointer.push_str(inventory);
        }
        format!("{shown}, and {hidden} more ({pointer})")
    }
}

// Replay selection flags in their original subcommand positions. Only the
// output format changes, including when human was explicitly requested.
fn json_command(args: impl Iterator<Item = std::ffi::OsString>) -> String {
    let mut command = String::from("no-mistakes");
    let mut args = args;
    while let Some(arg) = args.next() {
        let Some(value) = arg.to_str().filter(|s| !s.contains(char::is_control)) else {
            return "the same invocation with --format json".into();
        };
        if value == "--format" {
            args.next();
            continue;
        }
        if value.starts_with("--format=") {
            continue;
        }
        command.push(' ');
        if !value.is_empty()
            && value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_./=,:@".contains(&b))
        {
            command.push_str(value);
        } else {
            command.push('\'');
            command.push_str(&value.replace('\'', "'\\''"));
            command.push('\'');
        }
    }
    command.push_str(" --format json");
    command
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
