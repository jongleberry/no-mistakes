use super::{identifier, member, ungroup};
use tree_sitter::Node;

pub(super) fn contains_constructor(expression: Node<'_>, source: &str) -> bool {
    let mut pending = vec![expression];
    while let Some(node) = pending.pop() {
        match node.kind() {
            "function_declaration"
            | "lambda_literal"
            | "class_declaration"
            | "protocol_declaration" => continue,
            "call_expression" | "constructor_expression" => {
                let mut cursor = node.walk();
                let callee = node
                    .named_children(&mut cursor)
                    .find(|child| !child.is_extra());
                if callee.is_some_and(|callee| is_constructor(callee, source)) {
                    return true;
                }
            }
            _ => {}
        }
        let mut cursor = node.walk();
        pending.extend(
            node.named_children(&mut cursor)
                .filter(|child| !child.is_extra()),
        );
    }
    false
}

pub(super) fn is_constructor(callee: Node<'_>, source: &str) -> bool {
    let callee = ungroup(callee);
    let package_type = match member(callee, source) {
        Some((receiver, "init")) => ungroup(receiver),
        _ => callee,
    };
    match member(package_type, source) {
        Some((module, "Package")) => {
            identifier(ungroup(module), source) == Some("PackageDescription")
        }
        Some(_) => false,
        None => identifier(package_type, source) == Some("Package"),
    }
}
