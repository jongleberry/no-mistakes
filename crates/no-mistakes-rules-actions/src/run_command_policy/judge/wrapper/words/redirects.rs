//! Command words the grammar files under a redirect. In `x >f a`, `a` is a
//! second destination of `>f`, but Bash passes it to `x`.

use tree_sitter::Node;

/// The words of `command` that sit under its own redirects, or under those of
/// a statement that ends with it.
pub(in super::super) fn words(command: Node<'_>) -> Vec<Node<'_>> {
    let mut out = Vec::new();
    collect(command, &mut out);
    let mut current = command;
    while let Some(parent) = current.parent() {
        match parent.kind() {
            "redirected_statement" if parent.child_by_field_name("body") == Some(current) => {
                collect(parent, &mut out);
            }
            // A redirect after a pipeline or list belongs to its last command.
            "pipeline" | "list" | "negated_command" if is_last(parent, current) => {}
            _ => break,
        }
        current = parent;
    }
    out
}

fn is_last(parent: Node<'_>, child: Node<'_>) -> bool {
    let mut cursor = parent.walk();
    let last = parent
        .named_children(&mut cursor)
        .filter(|node| node.kind() != "comment")
        .last();
    last == Some(child)
}

fn collect<'a>(node: Node<'a>, out: &mut Vec<Node<'a>>) {
    let mut cursor = node.walk();
    for redirect in node.children_by_field_name("redirect", &mut cursor) {
        let mut inner = redirect.walk();
        match redirect.kind() {
            "file_redirect" => {
                // `<&-` and `>&-` close a descriptor, so they take no target.
                let closes = redirect
                    .children(&mut inner)
                    .any(|child| matches!(child.kind(), "<&-" | ">&-"));
                let destinations = redirect.children_by_field_name("destination", &mut inner);
                out.extend(destinations.skip(usize::from(!closes)));
            }
            "heredoc_redirect" => {
                out.extend(redirect.children_by_field_name("argument", &mut inner));
                collect(redirect, out);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
