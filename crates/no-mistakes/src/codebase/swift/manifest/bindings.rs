use super::super::scanner::{
    find_label_colon, find_matching_delimiter, read_static_string, static_string_arg, Scanner,
};
use super::SwiftManifestDiagnostic;

pub(super) fn validate_binding_list(body: &str) -> Result<(), SwiftManifestDiagnostic> {
    for binding in split_top_level_bindings(body) {
        if let Some(start) = code_start(binding) {
            validate_binding(&binding[start..])?;
        }
    }
    Ok(())
}

/// Where the first code after whitespace and comments starts.
fn code_start(text: &str) -> Option<usize> {
    let mut scanner = Scanner::new(text);
    std::iter::from_fn(|| scanner.next_code_index())
        .find(|&index| !text[index..].starts_with(char::is_whitespace))
}

pub(super) fn split_top_level_bindings(body: &str) -> Vec<&str> {
    let mut bindings = Vec::new();
    let mut start = 0;
    let mut depth = 0usize;
    let mut scanner = Scanner::new(body);
    while let Some(index) = scanner.next_code_index() {
        let ch = body[index..]
            .chars()
            .next()
            .expect("scanner index is valid");
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                bindings.push(&body[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    if !body[start..].trim().is_empty() {
        bindings.push(&body[start..]);
    }
    bindings
}

pub(super) fn validate_binding(binding: &str) -> Result<(), SwiftManifestDiagnostic> {
    if binding.starts_with('"') {
        let Some((_, end)) = read_static_string(binding, 0) else {
            return Err(SwiftManifestDiagnostic::UnsupportedDynamicDeclaration);
        };
        return (code_start(&binding[end..]).is_none())
            .then_some(())
            .ok_or(SwiftManifestDiagnostic::UnsupportedDynamicDeclaration);
    }
    for call in [".target", ".product", ".byName", ".plugin"] {
        if !binding.starts_with(call) {
            continue;
        }
        let open = call.len();
        let Some(close) = find_matching_delimiter(binding, open, '(', ')') else {
            return Err(SwiftManifestDiagnostic::UnsupportedDynamicDeclaration);
        };
        let args = &binding[open + 1..close];
        if code_start(&binding[close + 1..]).is_some() || static_string_arg(args, "name").is_none()
        {
            return Err(SwiftManifestDiagnostic::UnsupportedDynamicDeclaration);
        }
        let names_package = call == ".product" || find_label_colon(args, "package").is_some();
        if names_package && static_string_arg(args, "package").is_none() {
            return Err(SwiftManifestDiagnostic::UnsupportedDynamicDeclaration);
        }
        return Ok(());
    }
    Err(SwiftManifestDiagnostic::UnsupportedDynamicDeclaration)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
