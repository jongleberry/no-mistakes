use super::super::csharp_type_shape::CSharpTypeShape;
use super::typed_bindings::{ident, TypedBindings};
use std::rc::Rc;
use tree_sitter::Node;

pub(super) fn value_shape<'a>(
    node: Node<'a>,
    source: &'a str,
    bindings: &TypedBindings<'a>,
) -> Option<Rc<CSharpTypeShape>> {
    match node.kind() {
        "object_creation_expression" | "cast_expression" | "default_expression" => node
            .child_by_field_name("type")
            .and_then(|ty| bindings.type_shape(ty, source)),
        "implicit_object_creation_expression" => None,
        "identifier" => bindings
            .resolve(ident(node, source), node.start_byte(), source)
            .flatten(),
        "parenthesized_expression" | "checked_expression" | "ref_expression" => node
            .named_child(0)
            .and_then(|child| value_shape(child, source, bindings)),
        "postfix_unary_expression" if node.child(1).is_some_and(|n| n.kind() == "!") => node
            .named_child(0)
            .and_then(|child| value_shape(child, source, bindings)),
        "as_expression" => node
            .child_by_field_name("right")
            .and_then(|ty| bindings.type_shape(ty, source)),
        _ => None,
    }
}
