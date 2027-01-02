use super::super::csharp_type_shape::CSharpTypeShape;
use super::typed_bindings::{ident, TypedBindings};
use std::collections::BTreeSet;
use std::rc::Rc;
use tree_sitter::Node;

pub(super) fn value_shape<'a>(
    node: Node<'a>,
    source: &'a str,
    bindings: &TypedBindings<'a>,
) -> Option<Rc<CSharpTypeShape>> {
    let (shapes, unknown) = value_shapes(node, source, bindings);
    if unknown || shapes.len() != 1 {
        return None;
    }
    shapes.into_iter().next().map(Rc::new)
}

fn value_shapes<'a>(
    node: Node<'a>,
    source: &'a str,
    bindings: &TypedBindings<'a>,
) -> (BTreeSet<CSharpTypeShape>, bool) {
    match node.kind() {
        "object_creation_expression" | "cast_expression" | "default_expression" => single(
            node.child_by_field_name("type")
                .and_then(|ty| bindings.type_shape(ty, source))
                .map(|shape| (*shape).clone()),
        ),
        "implicit_object_creation_expression" => (BTreeSet::new(), true),
        "identifier" => match bindings.resolve(ident(node, source), node.start_byte(), source) {
            Some(Some(shape)) => single(Some((*shape).clone())),
            _ => (BTreeSet::new(), true),
        },
        "parenthesized_expression" | "checked_expression" | "ref_expression" => {
            super::legacy::first_named(node)
                .map(|child| value_shapes(child, source, bindings))
                .unwrap_or_default()
        }
        "postfix_unary_expression" if node.child(1).is_some_and(|n| n.kind() == "!") => {
            super::legacy::first_named(node)
                .map(|child| value_shapes(child, source, bindings))
                .unwrap_or_default()
        }
        "as_expression" => single(
            node.child_by_field_name("right")
                .and_then(|ty| bindings.type_shape(ty, source))
                .map(|shape| (*shape).clone()),
        ),
        "conditional_expression" => merge(
            node.child_by_field_name("consequence"),
            node.child_by_field_name("alternative"),
            source,
            bindings,
        ),
        "binary_expression"
            if node
                .child_by_field_name("operator")
                .is_some_and(|operator| operator.kind() == "??") =>
        {
            merge(
                node.child_by_field_name("left"),
                node.child_by_field_name("right"),
                source,
                bindings,
            )
        }
        "switch_expression" => switch_values(node, source, bindings),
        "null_literal" | "throw_expression" => (BTreeSet::new(), false),
        _ => (BTreeSet::new(), true),
    }
}

fn single(shape: Option<CSharpTypeShape>) -> (BTreeSet<CSharpTypeShape>, bool) {
    match shape {
        Some(shape) => (BTreeSet::from([shape]), false),
        None => (BTreeSet::new(), true),
    }
}

fn merge<'a>(
    left: Option<Node<'a>>,
    right: Option<Node<'a>>,
    source: &'a str,
    bindings: &TypedBindings<'a>,
) -> (BTreeSet<CSharpTypeShape>, bool) {
    let mut shapes = BTreeSet::new();
    let mut unknown = false;
    for node in [left, right].into_iter().flatten() {
        let (branch, branch_unknown) = value_shapes(node, source, bindings);
        shapes.extend(branch);
        unknown |= branch_unknown;
    }
    (shapes, unknown)
}

fn switch_values<'a>(
    node: Node<'a>,
    source: &'a str,
    bindings: &TypedBindings<'a>,
) -> (BTreeSet<CSharpTypeShape>, bool) {
    let mut shapes = BTreeSet::new();
    let mut unknown = false;
    for arm in node
        .named_children(&mut node.walk())
        .filter(|child| child.kind() == "switch_expression_arm")
    {
        let value = arm
            .named_children(&mut arm.walk())
            .filter(|child| !child.is_extra())
            .last();
        let Some(value) = value else {
            unknown = true;
            continue;
        };
        let (branch, branch_unknown) = value_shapes(value, source, bindings);
        shapes.extend(branch);
        unknown |= branch_unknown;
    }
    (shapes, unknown)
}
