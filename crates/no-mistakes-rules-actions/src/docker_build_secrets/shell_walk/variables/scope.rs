//! Which assignments and exports reach the command that reads a variable.

use tree_sitter::Node;

/// Whether what `node` sets is still there for `command`. A `(...)`, `$(...)`
/// or `<(...)`, a pipeline segment and a background job each keep their own
/// variables, so only a command inside the same one sees them.
pub(super) fn visible(node: Node<'_>, command: Node<'_>) -> bool {
    std::iter::successors(Some(node), Node::parent)
        .filter(|node| {
            matches!(
                node.kind(),
                "subshell" | "command_substitution" | "process_substitution"
            ) || node.parent().is_some_and(|up| up.kind() == "pipeline")
                || node.next_sibling().is_some_and(|next| next.kind() == "&")
        })
        .all(|own| own.start_byte() <= command.start_byte() && command.end_byte() <= own.end_byte())
}

/// An assignment replaces the value only when the command cannot run without
/// it: it sits in the command's block or in one around it. `+=` keeps it.
pub(super) fn runs_before(assignment: Node<'_>, command: Node<'_>) -> bool {
    if assignment.child(1).is_some_and(|op| op.kind() == "+=") {
        return false;
    }
    let mut block = assignment.parent();
    if block
        .is_some_and(|node| matches!(node.kind(), "declaration_command" | "variable_assignments"))
    {
        block = block.and_then(|node| node.parent());
    }
    let Some(block) = block else {
        return false;
    };
    // The other branches of an `if` run without its first one.
    std::iter::successors(Some(command), Node::parent)
        .find(|node| {
            node.parent()
                .is_some_and(|parent| parent.id() == block.id())
        })
        .is_some_and(|branch| !matches!(branch.kind(), "elif_clause" | "else_clause"))
}
