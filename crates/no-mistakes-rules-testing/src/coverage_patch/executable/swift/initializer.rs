use crate::coverage_patch::executable::tree::{has_named_child_kind, named_children};
use tree_sitter::Node;

/// Whether a property is a global or static stored property whose initializer
/// holds nothing llvm-cov maps: no closure, `??`, `&&`, `||` (each compiles to
/// an autoclosure), accessor or observer.
pub(super) fn is_unmapped(property: Node<'_>, source: &str) -> bool {
    let global = property
        .parent()
        .is_some_and(|parent| parent.kind() == "source_file");
    (global || is_static(property, source))
        && property.child_by_field_name("computed_value").is_none()
        && !has_named_child_kind(property, "willset_didset_block")
        && !holds_closure(property)
}

fn is_static(property: Node<'_>, source: &str) -> bool {
    named_children(property)
        .into_iter()
        .filter(|child| child.kind() == "modifiers")
        .flat_map(named_children)
        .any(|modifier| &source[modifier.byte_range()] == "static")
}

fn holds_closure(node: Node<'_>) -> bool {
    matches!(
        node.kind(),
        "lambda_literal"
            | "nil_coalescing_expression"
            | "conjunction_expression"
            | "disjunction_expression"
    ) || named_children(node).into_iter().any(holds_closure)
}
