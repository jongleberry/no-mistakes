use super::{field, Event};
use tree_sitter::Node;

pub(super) fn event(node: Node<'_>, source: &str) -> Event {
    let name = || field(node, source, "name").unwrap_or_default().to_owned();
    match node.kind() {
        "formal_parameters"
        | "attribute_list"
        | "const_declaration"
        | "property_declaration"
        | "enum_case" => Event::Skip,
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
