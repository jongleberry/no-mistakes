use super::children;
use tree_sitter::Node;

pub(super) fn function_name(node: Node<'_>) -> Option<Node<'_>> {
    match node.kind() {
        "function_declaration"
        | "local_function_declaration"
        | "local_function_statement"
        | "function_definition"
        | "method_declaration"
        | "constructor_declaration"
        | "compact_constructor_declaration"
        | "method"
        | "singleton_method" => node
            .child_by_field_name("name")
            .or_else(|| signature(node)?.child_by_field_name("name")),
        _ => None,
    }
}

pub(super) fn function_body(node: Node<'_>) -> Option<Node<'_>> {
    node.child_by_field_name("body")
        .or_else(|| child_kind(node, "function_body"))
}

fn signature(node: Node<'_>) -> Option<Node<'_>> {
    node.child_by_field_name("signature")
        .or_else(|| child_kind(node, "function_signature"))
}

pub(super) fn parameter_list(node: Node<'_>) -> Option<Node<'_>> {
    node.child_by_field_name("parameters")
        .or_else(|| child_kind(node, "function_value_parameters"))
}

pub(super) fn parameters(node: Node<'_>) -> Vec<Node<'_>> {
    let list = parameter_list(signature(node).unwrap_or(node));
    let mut names = Vec::new();
    for parameter in list
        .into_iter()
        .flat_map(children)
        .chain(children(node).filter(|child| child.kind() == "parameter"))
    {
        parameter_names(parameter, &mut names);
    }
    names
}

fn parameter_names<'tree>(node: Node<'tree>, names: &mut Vec<Node<'tree>>) {
    let mut cursor = node.walk();
    let start = names.len();
    names.extend(
        node.children_by_field_name("name", &mut cursor)
            .filter(|node| {
                matches!(
                    node.kind(),
                    "identifier" | "simple_identifier" | "variable_name" | "name"
                )
            }),
    );
    if names.len() != start {
        return;
    }
    match node.kind() {
        "identifier" | "simple_identifier" => names.push(node),
        "parameter" => names.extend(
            node.named_child(0)
                .filter(|child| matches!(child.kind(), "identifier" | "simple_identifier")),
        ),
        "destructured_parameter" | "optional_formal_parameters" => {
            for child in children(node) {
                parameter_names(child, names);
            }
        }
        _ => {}
    }
}

pub(super) fn construct(node: Node<'_>) -> Option<&'static str> {
    match node.kind() {
        "for" | "for_statement" | "enhanced_for_statement" | "for_clause" => Some("for"),
        "foreach_statement" | "for_each_statement" => Some("foreach"),
        "until" | "until_modifier" => Some("until"),
        "while"
        | "while_modifier"
        | "while_statement"
        | "repeat_while_statement"
        | "do_statement"
        | "do_while_statement" => Some("while"),
        _ => None,
    }
}

pub(super) fn is_repeated_child(extension: &str, node: Node<'_>, child: Node<'_>) -> bool {
    match node.kind() {
        "for" | "enhanced_for_statement" | "foreach_statement" | "for_each_statement" => {
            is_field(node, child, "body")
        }
        "for_clause" => !is_field(node, child, "initializer"),
        "for_statement" if extension == "go" => {
            !matches!(child.kind(), "for_clause" | "range_clause")
        }
        "for_statement" if extension == "kt" => {
            let mut cursor = node.walk();
            let closing = node.children(&mut cursor).find(|token| token.kind() == ")");
            closing.is_some_and(|closing| child.start_byte() >= closing.end_byte())
        }
        "do_statement" if extension == "swift" => false,
        "for_statement" if extension == "swift" => {
            matches!(child.kind(), "statements" | "where_clause")
        }
        "for_statement" => !["init", "initializer", "initialize", "value"]
            .iter()
            .any(|field| is_field(node, child, field)),
        _ => construct(node).is_some(),
    }
}

fn is_field(node: Node<'_>, child: Node<'_>, field: &str) -> bool {
    let mut cursor = node.walk();
    let found = node
        .children_by_field_name(field, &mut cursor)
        .any(|candidate| candidate == child);
    found
}

pub(super) fn iterator_body(node: Node<'_>, child: Node<'_>) -> bool {
    node.kind() == "call" && is_field(node, child, "block")
}

pub(super) fn closure(node: Node<'_>) -> bool {
    matches!(
        node.kind(),
        "lambda"
            | "lambda_expression"
            | "anonymous_function"
            | "func_literal"
            | "arrow_function"
            | "function_expression"
            | "lambda_literal"
            | "anonymous_method_expression"
    )
}

pub(super) fn child_kind<'tree>(node: Node<'tree>, kind: &str) -> Option<Node<'tree>> {
    children(node).find(|child| child.kind() == kind)
}
