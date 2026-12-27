use super::{field, Event, Node};

pub(super) fn event(node: Node<'_>, source: &str) -> Event {
    let name = || field(node, source, "name").unwrap_or_default().to_owned();
    match node.kind() {
        "annotation" => Event::Skip,
        // Constructor arguments run in the caller. Only the anonymous body
        // starts a new scope for field initializers and methods.
        "class_body"
            if node
                .parent()
                .is_some_and(|parent| parent.kind() == "object_creation_expression") =>
        {
            Event::Enter("<anonymous>".into())
        }
        "class_declaration"
        | "interface_declaration"
        | "record_declaration"
        | "enum_declaration" => Event::Enter(name()),
        "method_declaration" | "constructor_declaration" | "compact_constructor_declaration"
            if node.child_by_field_name("body").is_some() =>
        {
            Event::Callable(name())
        }
        "lambda_expression" => Event::Callable("<closure>".into()),
        // One branch for a case label even when it lists multiple constants.
        "switch_label" if node.child(0).is_some_and(|child| child.kind() == "case") => {
            Event::Decision
        }
        "if_statement"
        | "ternary_expression"
        | "while_statement"
        | "do_statement"
        | "for_statement"
        | "enhanced_for_statement"
        | "catch_clause"
        | "guard"
        | "&&"
        | "||" => Event::Decision,
        _ => Event::Other,
    }
}
