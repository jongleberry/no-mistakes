//! Syntax errors in tree-sitter trees, and how rules report them.
use tree_sitter::Node;

/// Reason a Swift file is not analyzed. It does not call the source wrong,
/// because the grammar lacks some forms that the Swift compiler accepts.
pub const SWIFT_PARSE_FAILURE: &str = "no-mistakes could not parse this Swift file";

/// Whether a part of `node` could not be parsed. Use it instead of
/// `Node::has_error` where the source can be Swift: tree-sitter-swift 0.7.4 has
/// no rule for the value `()` and adds a `!` of no width between the parentheses.
/// All other nodes and positions are right. No other grammar builds this shape.
pub fn has_syntax_error(node: Node<'_>) -> bool {
    let mut pending = vec![node];
    while let Some(node) = pending.pop() {
        let before = pending.len();
        let mut cursor = node.walk();
        pending.extend(node.children(&mut cursor).filter(Node::has_error));
        // An error no child has is in the node itself, or in a missing token that
        // the grammar hides: `let = 3` has a name without any text.
        let is_innermost = pending.len() == before && node.has_error();
        if node.is_error() || (is_innermost && !is_unit_value(node)) {
            return true;
        }
    }
    false
}

// The `!` stands alone between the parentheses: `(,)` gets the same `!`, but it is
// an error in Swift too. In `case .success(()):` a pattern holds the `!`.
fn is_unit_value(missing: Node<'_>) -> bool {
    let mut part = missing;
    while let Some(parent) = part.parent() {
        let mut cursor = parent.walk();
        let parts = parent
            .children(&mut cursor)
            .filter(|child| !child.is_extra());
        let kinds: Vec<_> = parts.map(|child| child.kind()).collect();
        if kinds.len() > 1 {
            return missing.kind() == "!" && kinds == ["(", part.kind(), ")"];
        }
        part = parent;
    }
    false
}

/// The message for a file that stops a rule. `goal` says what the rule needs it for.
pub fn unparsed_file_message(reason: &str, goal: &str) -> String {
    if reason == SWIFT_PARSE_FAILURE {
        format!("{reason}. If it does not compile, repair it so {goal}. If it compiles, its syntax is not supported yet.")
    } else {
        format!("{reason}. Repair this file so {goal}.")
    }
}
