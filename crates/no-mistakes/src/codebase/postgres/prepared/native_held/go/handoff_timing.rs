//! Whether a release in a helper is certain, and whether a `defer` delays it.
use super::super::model::Effect;
use super::paths::named_children;
use tree_sitter::Node;

/// `Unknown` when some path through `body` can leave without reaching `call`.
pub(super) fn timing(call: Node<'_>, body: Node<'_>) -> Effect {
    let mut child = call;
    let mut deferred = false;
    let start = call.start_byte();
    while child != body {
        let Some(parent) = child.parent() else {
            return Effect::Unknown;
        };
        let runs = match parent.kind() {
            "defer_statement" => {
                deferred = true;
                true
            }
            // Only the literal of `defer func() { ... }()` is certain to run.
            "func_literal" => {
                let called = parent.parent().filter(|outer| {
                    outer.kind() == "call_expression"
                        && outer.child_by_field_name("function") == Some(parent)
                });
                called
                    .and_then(|outer| outer.parent())
                    .is_some_and(|outer| outer.kind() == "defer_statement")
                    && !returns_before(child, start)
            }
            _ => runs(parent, child),
        };
        if !runs {
            return Effect::Unknown;
        }
        child = parent;
    }
    if returns_before(body, start) {
        Effect::Unknown
    } else if deferred {
        Effect::ReleasesAtReturn
    } else {
        Effect::ReleasesDuring
    }
}

/// Whether `child` runs each time `parent` does.
pub(super) fn runs(parent: Node<'_>, child: Node<'_>) -> bool {
    match parent.kind() {
        "if_statement" => {
            parent.child_by_field_name("initializer") == Some(child)
                || parent.child_by_field_name("condition") == Some(child)
        }
        "binary_expression" => parent.child_by_field_name("left") == Some(child),
        kind => matches!(
            kind,
            "block"
                | "statement_list"
                | "expression_statement"
                | "return_statement"
                | "expression_list"
                | "short_var_declaration"
                | "assignment_statement"
                | "var_declaration"
                | "var_spec"
                | "call_expression"
                | "argument_list"
                | "unary_expression"
                | "parenthesized_expression"
        ),
    }
}

/// Whether the function of `body` can return before the byte `end`.
fn returns_before(body: Node<'_>, end: usize) -> bool {
    let mut stack = vec![body];
    while let Some(node) = stack.pop() {
        if node.kind() == "return_statement" && node.end_byte() <= end {
            return true;
        }
        let nested = named_children(node).into_iter();
        stack.extend(nested.filter(|child| child.kind() != "func_literal"));
    }
    false
}
