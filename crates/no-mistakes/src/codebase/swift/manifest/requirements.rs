use super::super::scanner::{is_identifier_char, read_static_string, Scanner};

const REQUIREMENT_KINDS: [&str; 5] = [
    "branch",
    "exact",
    "revision",
    "upToNextMajor",
    "upToNextMinor",
];

/// Whether a `.package` argument without a label, such as `.exact("1.0.0")` or
/// `"1.0.0"..<"2.0.0"`, holds only literals. An argument with a label is
/// `true` here, because `validate_package_declaration` checks those by name.
pub(super) fn is_static_requirement(argument: &str) -> bool {
    let mut scanner = Scanner::new(argument);
    let mut previous = None;
    while let Some(index) = scanner.next_code_index() {
        let rest = &argument[index..];
        let ch = rest
            .chars()
            .next()
            .expect("scanner indices are character boundaries");
        if ch == '"' && read_static_string(argument, index).is_none() {
            return false;
        }
        if ch.is_alphabetic() || ch == '_' {
            let end = rest
                .find(|ch| !is_identifier_char(ch))
                .unwrap_or(rest.len());
            let has_label = rest[end..].trim_start().starts_with(':');
            if has_label && previous.is_none() {
                return true;
            }
            let word = &rest[..end];
            let is_kind = previous == Some('.') && REQUIREMENT_KINDS.contains(&word);
            if !has_label && !is_kind && word != "Version" {
                return false;
            }
            scanner.skip_to(index + end);
        }
        if !ch.is_whitespace() {
            previous = Some(ch);
        }
    }
    true
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
