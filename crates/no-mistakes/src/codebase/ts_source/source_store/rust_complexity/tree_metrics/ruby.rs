use super::{field, Event};
use tree_sitter::Node;

pub(super) fn event(node: Node<'_>, source: &str) -> Event {
    // The anonymous keyword token and its named syntax node can both be
    // called "if", "while" or "rescue". Count only the enclosing node.
    if !node.is_named() {
        return Event::Other;
    }
    let name = || field(node, source, "name").unwrap_or_default();
    match node.kind() {
        "class" | "module" => Event::Enter(name().into()),
        "singleton_class" => Event::Enter(format!(
            "<<{}",
            field(node, source, "value").unwrap_or("self")
        )),
        "method" => Event::Callable(name().into()),
        "singleton_method" => {
            let receiver = field(node, source, "object").unwrap_or_default();
            Event::Callable(format!("{receiver}.{}", name()))
        }
        "lambda" => Event::Callable("<closure>".into()),
        "block" | "do_block" if !node.parent().is_some_and(|p| p.kind() == "lambda") => {
            Event::Callable("<closure>".into())
        }
        "if" | "if_modifier" | "if_guard" | "elsif" | "unless" | "unless_modifier"
        | "unless_guard" | "conditional" | "while" | "while_modifier" | "until"
        | "until_modifier" | "for" | "when" | "in_clause" | "rescue" | "rescue_modifier" => {
            Event::Decision
        }
        "binary" | "operator_assignment"
            if matches!(
                field(node, source, "operator"),
                Some("&&" | "||" | "&&=" | "||=" | "and" | "or")
            ) =>
        {
            Event::Decision
        }
        _ => Event::Other,
    }
}

pub(super) fn body(node: Node<'_>) -> Option<Node<'_>> {
    let body = node.child_by_field_name("body")?;
    if node.kind() == "lambda" {
        body.child_by_field_name("body")
    } else {
        Some(body)
    }
}
