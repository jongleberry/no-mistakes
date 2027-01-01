use super::{children, text};
use tree_sitter::Node;

// Do not interpret a vendor constant with the same name as a local one.
pub(super) fn resolve<'a>(class: Node<'a>, value: Node<'a>, source: &str) -> Node<'a> {
    if value.kind() != "class_constant_access_expression" {
        return value;
    }
    let mut parts = children(value);
    if !parts
        .next()
        .is_some_and(|n| text(n, source).eq_ignore_ascii_case("self"))
    {
        return value;
    }
    let Some(key) = parts.next() else {
        return value;
    };
    class
        .child_by_field_name("body")
        .into_iter()
        .flat_map(children)
        .filter(|n| n.kind() == "const_declaration")
        .flat_map(children)
        .filter(|n| n.kind() == "const_element")
        .find(|n| {
            children(*n)
                .next()
                .is_some_and(|name| text(name, source) == text(key, source))
        })
        .and_then(|n| children(n).last())
        .unwrap_or(value)
}

pub(super) fn literal_method<'a>(value: Node<'_>, source: &'a str) -> Option<&'a str> {
    let quote = match value.kind() {
        "string" => '\'',
        "encapsed_string" => '"',
        _ => return None,
    };
    text(value, source).strip_prefix(quote)?.strip_suffix(quote)
}
