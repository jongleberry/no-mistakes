use super::{field, Event, Node};

pub(super) fn event(node: Node<'_>, source: &str) -> Event {
    let name = || {
        field(node, source, "name")
            .unwrap_or("Companion")
            .to_owned()
    };
    match node.kind() {
        "class_declaration" | "object_declaration" | "companion_object" => Event::Enter(name()),
        "function_declaration" if has_child(node, "function_body") => Event::Callable(name()),
        "secondary_constructor" if has_child(node, "block") => {
            Event::Callable("constructor".into())
        }
        "anonymous_initializer" => Event::Callable("init".into()),
        "getter" | "setter" if has_child(node, "function_body") => {
            Event::Callable(node.kind().into())
        }
        "anonymous_function" | "lambda_literal" => Event::Callable("<closure>".into()),
        // Only non-else entries carry a condition. Count one branch per result.
        "when_entry" if node.child_by_field_name("condition").is_some() => Event::Decision,
        "if_expression" | "for_statement" | "while_statement" | "do_while_statement"
        | "catch_block" | "&&" | "||" | "?:" => Event::Decision,
        _ => Event::Other,
    }
}

fn has_child(node: Node<'_>, kind: &str) -> bool {
    let mut cursor = node.walk();
    let found = node
        .named_children(&mut cursor)
        .any(|child| child.kind() == kind);
    found
}
