use super::{field, Event};
use tree_sitter::Node;

pub(super) fn event(node: Node<'_>, source: &str) -> Event {
    let name = || field(node, source, "name").unwrap_or_default().to_owned();
    match node.kind() {
        // Walk promoted parameters for hooks, but never score defaults.
        "simple_parameter" | "variadic_parameter" | "property_element" | "attribute_list"
        | "const_declaration" | "enum_case" => Event::Skip,
        "property_declaration" | "property_promotion_parameter" => {
            let mut cursor = node.walk();
            let mut children = node.named_children(&mut cursor);
            if !children.any(|child| child.kind() == "property_hook_list") {
                return Event::Skip;
            }
            let property = node
                .named_children(&mut node.walk())
                .find(|child| child.kind() == "property_element")
                .unwrap_or(node);
            Event::Enter(field(property, source, "name").unwrap_or_default().into())
        }
        "property_hook" if node.child_by_field_name("body").is_some() => {
            let hook = node
                .named_children(&mut node.walk())
                .find(|child| child.kind() == "name")
                .map(|child| &source[child.byte_range()])
                .unwrap_or_default();
            Event::Callable(hook.into())
        }
        "namespace_definition" if node.child_by_field_name("body").is_none() => {
            Event::Namespace(format!("{}::", name()))
        }
        "namespace_definition" if node.child_by_field_name("name").is_some() => {
            Event::Enter(name())
        }
        "class_declaration" | "trait_declaration" | "enum_declaration" => Event::Enter(name()),
        "function_definition" | "method_declaration"
            if node.child_by_field_name("body").is_some() =>
        {
            Event::Callable(name())
        }
        "anonymous_function" | "arrow_function" => Event::Callable("<closure>".into()),
        "if_statement"
        | "else_if_clause"
        | "conditional_expression"
        | "for_statement"
        | "foreach_statement"
        | "while_statement"
        | "do_statement"
        | "case_statement"
        | "match_conditional_expression"
        | "catch_clause" => Event::Decision,
        "binary_expression" | "augmented_assignment_expression"
            if field(node, source, "operator").is_some_and(short_circuit) =>
        {
            Event::Decision
        }
        _ => Event::Other,
    }
}

fn short_circuit(operator: &str) -> bool {
    matches!(operator, "&&" | "||" | "??" | "??=")
        || operator.eq_ignore_ascii_case("and")
        || operator.eq_ignore_ascii_case("or")
}

pub(super) fn body(node: Node<'_>) -> Option<Node<'_>> {
    if !matches!(
        node.kind(),
        "anonymous_function" | "arrow_function" | "property_hook"
    ) {
        return None;
    }
    let body = node.child_by_field_name("body")?;
    if body.kind() != "compound_statement" {
        return Some(body);
    }
    let mut cursor = body.walk();
    let first = body
        .named_children(&mut cursor)
        .find(|child| !child.is_extra());
    first
}
