use std::hash::Hash;

pub(crate) const SHOWN_LOCATIONS: usize = 10;

const POSTGRES_LOCK_INVENTORY_POINTER: &str =
    "see lock sites in the configured inventory scope, including baselined entries, with";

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

/// Splits off the location a message repeats: `file:line:`, `file:line:column:`,
/// or a plain `file: `. A message that names another line is kept whole.
pub(crate) fn without_location_prefix<'a>(
    file: &str,
    line: usize,
    message: &'a str,
) -> MessageWithoutLocation<'a> {
    let prefix = format!("{file}:{line}:");
    let Some(rest) = message.strip_prefix(&prefix) else {
        let plain = message
            .strip_prefix(file)
            .and_then(|rest| rest.strip_prefix(": "))
            .filter(|_| !file.is_empty());
        return MessageWithoutLocation {
            text: plain.unwrap_or(message),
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

pub(crate) fn locations_preview<T>(findings: &[&T], location: impl Fn(&T) -> String) -> String {
    locations_preview_with_inventory(findings, location, false)
}

pub(crate) fn locations_preview_with_inventory<T>(
    findings: &[&T],
    location: impl Fn(&T) -> String,
    include_lock_inventory: bool,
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
        let args = no_mistakes_invocation::current_cli_args();
        let command = json_command(args.iter().skip(1).cloned());
        let mut pointer = format!("see all with {command}");
        if include_lock_inventory {
            pointer.push_str("; ");
            pointer.push_str(POSTGRES_LOCK_INVENTORY_POINTER);
            pointer.push(' ');
            pointer.push_str(&inventory_command(args.into_iter().skip(1)));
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
        let Some(value) = arg.to_str() else {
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
        let Some(argument) = no_mistakes_invocation::platform::rerun::argument(value) else {
            return "the same invocation with --format json".into();
        };
        command.push_str(&argument);
    }
    command.push_str(" --format json");
    command
}

// Inventory has its own selection semantics. Only replay the shared scope.
fn inventory_command(args: impl Iterator<Item = std::ffi::OsString>) -> String {
    let mut command = String::from("`no-mistakes postgres lock-inventory");
    let mut path_expected = false;
    for arg in args {
        let Some(value) = arg.to_str().filter(|s| !s.contains(char::is_control)) else {
            return "`postgres lock-inventory` using the same root and config".into();
        };
        if path_expected || matches!(value.split('=').next(), Some("--root" | "--config")) {
            push_argument(&mut command, value);
            path_expected = !path_expected && !value.contains('=');
        }
    }
    command.push('`');
    command
}

fn push_argument(command: &mut String, value: &str) {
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
