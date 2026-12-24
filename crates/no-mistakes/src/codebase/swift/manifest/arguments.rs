use super::super::scanner::{find_label_colon, read_quoted_string, string_arg, Scanner};
use std::path::{Path, PathBuf};

/// The name of a target or product when it is one string literal:
/// `"Feature" + name` starts with a literal but has another name.
pub(super) fn literal_name(body: &str) -> Option<String> {
    let name = string_arg(body, "name")?;
    let value = body[find_label_colon(body, "name")? + 1..].trim_start();
    let (_, end) = read_quoted_string(value, 0)?;
    complete_argument(&value[end..]).then_some(name)
}

/// `path: nil` is the same as no path.
pub(super) fn has_value(body: &str, label: &str) -> bool {
    find_label_colon(body, label).is_some_and(|colon| {
        let value = body[colon + 1..].trim_start();
        !value.strip_prefix("nil").is_some_and(complete_argument)
    })
}

/// The value of an argument when it is one whole string literal.
pub(super) fn literal_argument(body: &str, label: &str) -> Option<String> {
    let colon = find_label_colon(body, label)?;
    let value = body[colon + 1..].trim_start();
    value.strip_prefix('"')?;
    let (text, end) = read_quoted_string(value, 0)?;
    (!text.contains('\\') && complete_argument(&value[end..])).then_some(text)
}

// Only narrow membership for fully literal Swift arrays. A computed list
// cannot establish that an otherwise eligible source is absent.
pub(super) fn source_paths(body: &str, label: &str) -> Option<Vec<PathBuf>> {
    let (_, end, array) = super::labeled_array_range(body, label)?;
    if !complete_argument(&body[end..]) {
        return None;
    }
    let mut paths = Vec::new();
    let mut scanner = Scanner::new(array);
    while let Some(index) = scanner.next_code_index() {
        match array.as_bytes()[index] {
            b'"' => {
                let (value, _) = read_quoted_string(array, index)?;
                if value.contains('\\') {
                    return None;
                }
                paths.push(crate::codebase::ts_resolver::normalize_path(Path::new(
                    &value,
                )));
            }
            b',' => {}
            byte if byte.is_ascii_whitespace() => {}
            _ => return None,
        }
    }
    Some(paths)
}

// A literal followed by an operator or method call is only a prefix.
pub(super) fn complete_argument(tail: &str) -> bool {
    let mut rest = Scanner::new(tail);
    while let Some(index) = rest.next_code_index() {
        let byte = tail.as_bytes()[index];
        if !byte.is_ascii_whitespace() {
            return byte == b',';
        }
    }
    true
}
