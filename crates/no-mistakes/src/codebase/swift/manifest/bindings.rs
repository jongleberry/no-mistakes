use super::super::scanner::{
    find_matching_delimiter, read_quoted_string, static_string_arg, Scanner,
};
use super::SwiftManifestDiagnostic;

pub(super) fn validate_binding_list(body: &str) -> Result<(), SwiftManifestDiagnostic> {
    for binding in split_top_level_bindings(body) {
        validate_binding(binding.trim())?;
    }
    Ok(())
}

fn split_top_level_bindings(body: &str) -> Vec<&str> {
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
        let Some((_, end)) = read_quoted_string(binding, 0) else {
            return Err(SwiftManifestDiagnostic::UnsupportedDynamicDeclaration);
        };
        return (binding[end..].trim().is_empty())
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
        if !binding[close + 1..].trim().is_empty() || static_string_arg(args, "name").is_none() {
            return Err(SwiftManifestDiagnostic::UnsupportedDynamicDeclaration);
        }
        if call == ".product" && static_string_arg(args, "package").is_none() {
            return Err(SwiftManifestDiagnostic::UnsupportedDynamicDeclaration);
        }
        return Ok(());
    }
    Err(SwiftManifestDiagnostic::UnsupportedDynamicDeclaration)
}
