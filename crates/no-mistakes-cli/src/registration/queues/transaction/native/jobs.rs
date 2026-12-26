use super::{arg, children, text, walk, Hit, Node, Targets};

fn api<'s>(node: Node<'_>, source: &'s str) -> Option<(&'s str, &'s str)> {
    let (receiver, method) = match node.kind() {
        "call" => ("receiver", "method"),
        "scoped_call_expression" => ("scope", "name"),
        _ => return None,
    };
    let class = node.child_by_field_name(receiver)?;
    if !matches!(
        class.kind(),
        "constant" | "scope_resolution" | "name" | "qualified_name" | "relative_name"
    ) {
        return None;
    }
    Some((
        text(class, source),
        text(node.child_by_field_name(method)?, source),
    ))
}

fn callback<'a>(node: Node<'a>, index: usize, source: &str) -> Option<Node<'a>> {
    if node.kind() == "call" {
        // Ruby passes the block separately, after positional arguments.
        let count = node.child_by_field_name("arguments").map_or(0, |a| {
            children(a)
                .filter(|n| !matches!(n.kind(), "pair" | "hash_splat_argument"))
                .count()
        });
        return (count == index)
            .then(|| node.child_by_field_name("block"))??
            .child_by_field_name("body");
    }
    // Laravel permits callback: and attempts: in either order.
    let args = node.child_by_field_name("arguments")?;
    let named = children(args).find(|a| {
        index == 0
            && a.child_by_field_name("name")
                .is_some_and(|n| text(n, source) == "callback")
    });
    let argument =
        named.or_else(|| arg(node, index).filter(|a| a.child_by_field_name("name").is_none()))?;
    let closure = children(argument).last()?;
    matches!(closure.kind(), "anonymous_function" | "arrow_function")
        .then(|| closure.child_by_field_name("body"))?
}

pub(super) fn check(root: Node<'_>, source: &str, t: &Targets<'_>) -> Vec<Hit> {
    let mut hits = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for call in walk(root, &[]) {
        let Some(body) = api(call, source)
            .and_then(|key| t.transactions.get(&key))
            .and_then(|index| callback(call, *index, source))
        else {
            continue;
        };
        for send in walk(
            body,
            &[
                "block",
                "do_block",
                "lambda",
                "method",
                "singleton_method",
                "class",
                "module",
                "anonymous_function",
                "arrow_function",
                "function_definition",
                "method_declaration",
            ],
        ) {
            let Some((class, method)) = api(send, source) else {
                continue;
            };
            let supported = match send.kind() {
                "call" => matches!(method, "perform_async" | "perform_later"),
                // Chained pending dispatches can opt into afterCommit.
                _ => {
                    method == "dispatch"
                        && send
                            .parent()
                            .is_some_and(|p| p.kind() == "expression_statement")
                }
            };
            if supported && t.publishers.contains(&(class, method)) && seen.insert(send.id()) {
                hits.push((send.start_position().row + 1, method.into(), class.into()));
            }
        }
    }
    hits
}
