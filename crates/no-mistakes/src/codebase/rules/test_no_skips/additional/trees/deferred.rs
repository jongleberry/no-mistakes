use super::{field, Node};

pub(super) fn deferred(node: Node<'_>, source: &str) -> bool {
    let constructor = matches!(
        (
            field(node, "receiver", source),
            field(node, "method", source)
        ),
        ("" | "Kernel" | "::Kernel", "proc" | "lambda") | ("Proc" | "::Proc", "new")
    );
    constructor
        && !node.parent().is_some_and(|parent| {
            parent.child_by_field_name("receiver") == Some(node)
                && field(parent, "method", source) == "call"
        })
}
