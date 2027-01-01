use super::{field, Event, Node};

pub(super) fn event(node: Node<'_>, source: &str) -> Event {
    let name = || {
        field(node, source, "name")
            .unwrap_or("Companion")
            .to_owned()
    };
    match node.kind() {
        "annotation" | "file_annotation" => Event::Skip,
        // Superclass arguments execute in the caller, before the object body.
        "class_body"
            if node
                .parent()
                .is_some_and(|parent| parent.kind() == "object_literal") =>
        {
            Event::Enter("<anonymous>".into())
        }
        "class_declaration" | "object_declaration" | "companion_object" => Event::Enter(name()),
        "function_declaration" if child(node, "function_body").is_some() => Event::Callable(name()),
        "secondary_constructor" => Event::Callable("constructor".into()),
        "anonymous_initializer" => Event::Callable("init".into()),
        "getter" | "setter" if child(node, "function_body").is_some() => {
            let property = node
                .parent()
                .and_then(|parent| child(parent, "variable_declaration"))
                .and_then(|variable| child(variable, "identifier"))
                .map(|name| &source[name.byte_range()])
                .unwrap_or("<property>");
            Event::Callable(format!("{property}::{}", node.kind()))
        }
        "anonymous_function" | "lambda_literal" => Event::Callable("<closure>".into()),
        // Only non-else entries carry a condition. Count one branch per result.
        "when_entry" if node.child_by_field_name("condition").is_some() => Event::Decision,
        "if_expression" | "for_statement" | "while_statement" | "do_while_statement"
        | "catch_block" | "&&" | "||" | "?:" => Event::Decision,
        _ => Event::Other,
    }
}

fn child<'a>(node: Node<'a>, kind: &str) -> Option<Node<'a>> {
    let mut cursor = node.walk();
    let found = node
        .named_children(&mut cursor)
        .find(|child| child.kind() == kind);
    found
}

/// The pinned grammar inserts a hidden separator after a final member on
/// the same line as the closing brace. It appears in the tree's S-expression
/// but not in children(). Require each missing token to end its class body.
pub(super) fn only_missing_final_separator(root: Node<'_>) -> bool {
    let tree = root.to_sexp();
    if tree.contains("(ERROR") {
        return false;
    }
    let Some((_, missing)) = tree.split_once("(MISSING ") else {
        return false;
    };
    missing
        .split("(MISSING ")
        .all(|token| token.starts_with("_class_member_semi))"))
}

/// At file scope the Kotlin grammar can split @A @B(1) into nested
/// annotated expressions followed by a bare function declaration.
pub(super) fn detached_annotation(node: Node<'_>) -> Option<u32> {
    if node.kind() != "function_declaration" || node.parent()?.kind() != "source_file" {
        return None;
    }
    let first = node.prev_named_sibling()?;
    let mut current = first;
    while current.kind() == "annotated_expression" {
        let annotation = current.named_child(0)?;
        current = current.named_child(1)?;
        if current.kind() == "parenthesized_expression"
            && annotation.end_byte() == current.start_byte()
        {
            return Some(first.start_position().row as u32 + 1);
        }
    }
    None
}
