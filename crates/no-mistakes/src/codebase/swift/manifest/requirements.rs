use super::constants::is_static;
use super::written::argument_values;
use tree_sitter::Node;

const REQUIREMENT_KINDS: [&str; 6] = [
    ".branch",
    ".exact",
    ".revision",
    ".upToNextMajor",
    ".upToNextMinor",
    "Version",
];

/// Whether these arguments of `.package(...)` give a source, and hold only
/// literals. Labels that are not listed here, such as `traits:`, are not checked.
pub(super) fn is_static_package(arguments: Node<'_>, source: &str) -> bool {
    let values = argument_values(arguments, source);
    let is_source = |label: Option<&str>| matches!(label, Some("path" | "url" | "id"));
    !arguments.has_error()
        && values.iter().any(|(label, _)| is_source(*label))
        && values.iter().all(|(label, value)| match label {
            None => is_static_requirement(*value, source),
            Some("name" | "path" | "url" | "id" | "from" | "exact" | "branch" | "revision") => {
                is_static(*value, source)
            }
            Some(_) => true,
        })
}

/// `.exact("1.0.0")`, `"1.0.0"..<"2.0.0"` or `Version(1, 0, 0)`.
fn is_static_requirement(value: Node<'_>, source: &str) -> bool {
    let is_side = |field| {
        let side = value.child_by_field_name(field);
        side.is_some_and(|side| is_static_requirement(side, source))
    };
    match value.kind() {
        "integer_literal" => true,
        "array_literal" => {
            let mut cursor = value.walk();
            let mut items = value.named_children(&mut cursor);
            items.all(|item| item.is_extra() || is_static_requirement(item, source))
        }
        "range_expression" => is_side("start") && is_side("end"),
        "call_expression" => {
            let callee = value.named_child(0).map(|node| &source[node.byte_range()]);
            let arguments = value
                .named_child(1)
                .and_then(|suffix| suffix.named_child(0));
            callee.is_some_and(|callee| REQUIREMENT_KINDS.contains(&callee))
                && arguments.is_some_and(|arguments| {
                    let mut values = argument_values(arguments, source).into_iter();
                    values.all(|(_, value)| is_static_requirement(value, source))
                })
        }
        _ => is_static(value, source),
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
