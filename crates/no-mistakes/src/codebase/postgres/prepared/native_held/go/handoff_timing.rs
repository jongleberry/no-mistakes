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
            "func_literal" => {
                deferred = false;
                runs(parent, child, start)
            }
            _ => runs(parent, child, start),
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

/// Whether `child` runs, as far as the byte `at`, each time `parent` does.
pub(super) fn runs(parent: Node<'_>, child: Node<'_>, at: usize) -> bool {
    match parent.kind() {
        // Only a function literal that is called where it stands is certain to run.
        "func_literal" => !is_uncalled(parent) && !returns_before(child, at),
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

/// Whether `node` is a function literal that is not called where it stands.
pub(super) fn is_uncalled(node: Node<'_>) -> bool {
    node.kind() == "func_literal"
        && node.parent().is_none_or(|parent| {
            parent.kind() != "call_expression"
                || parent.child_by_field_name("function") != Some(node)
        })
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
