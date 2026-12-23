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
pub(super) fn has_path(body: &str) -> bool {
    find_label_colon(body, "path").is_some_and(|colon| {
        let value = body[colon + 1..].trim_start();
        !value.strip_prefix("nil").is_some_and(complete_argument)
    })
}

pub(super) fn literal_path(body: &str) -> Option<String> {
    let colon = find_label_colon(body, "path")?;
    let value = body[colon + 1..].trim_start();
    value.strip_prefix('"')?;
    let (path, end) = read_quoted_string(value, 0)?;
    (!path.contains('\\') && complete_argument(&value[end..])).then_some(path)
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

/// Whether the text `list_body` found has only string literals as items.
pub(super) fn is_literal_list(list: &str) -> bool {
    let mut scanner = Scanner::new(list);
    let mut previous = b',';
    while let Some(index) = scanner.next_code_index() {
        let byte = list.as_bytes()[index];
        let is_read = match byte {
            b'"' => read_quoted_string(list, index).is_some_and(|(text, _)| !text.contains('\\')),
            // Between two lists, not between two parts of a name.
            b'+' => previous == b']',
            _ => byte.is_ascii_whitespace() || b",[]".contains(&byte),
        };
        if !is_read {
            return false;
        }
        if !byte.is_ascii_whitespace() {
            previous = byte;
        }
    }
    true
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
