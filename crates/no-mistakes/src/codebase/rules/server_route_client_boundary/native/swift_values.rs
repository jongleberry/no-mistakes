use super::{is_url_session_expr, text, Bindings, Node};

// Only result expressions supply the bound value. A ternary condition or a
// closure's setup statements can use a session without returning it.
pub(super) fn any_result(node: Node<'_>, mut matches: impl FnMut(Node<'_>) -> bool) -> bool {
    let fields = match node.kind() {
        "nil_coalescing_expression" => ["value", "if_nil"],
        "ternary_expression" => ["if_true", "if_false"],
        "call_expression" => {
            let Some(lambda) = node.named_child(0).filter(|c| c.kind() == "lambda_literal") else {
                return false;
            };
            let mut cursor = lambda.walk();
            let Some(body) = lambda
                .named_children(&mut cursor)
                .find(|c| c.kind() == "statements")
            else {
                return false;
            };
            let mut cursor = body.walk();
            return body.named_children(&mut cursor).any(|statement| {
                if statement.kind() == "control_transfer_statement" {
                    statement
                        .child_by_field_name("result")
                        .is_some_and(&mut matches)
                } else {
                    body.named_child_count() == 1 && matches(statement)
                }
            });
        }
        _ => return false,
    };
    fields
        .into_iter()
        .any(|field| node.child_by_field_name(field).is_some_and(&mut matches))
}

pub(super) fn mentions_session(node: Node<'_>, source: &str, sessions: &Bindings) -> bool {
    if matches!(node.kind(), "simple_identifier" | "type_identifier")
        && text(Some(node), source) == Some("URLSession")
        || is_url_session_expr(node, source, sessions)
    {
        return true;
    }
    let mut cursor = node.walk();
    let found = node
        .named_children(&mut cursor)
        .any(|c| mentions_session(c, source, sessions));
    found
}

use super::helpers::nav_parts;
const URL_SESSION_METHODS: &[&str] = &[
    "data",
    "dataTask",
    "download",
    "downloadTask",
    "upload",
    "uploadTask",
    "bytes",
];

pub(super) fn is_client_call(
    node: Node<'_>,
    source: &str,
    sessions: &Bindings,
    unresolved: &mut Option<String>,
) -> bool {
    let Some(callee) = node
        .named_child(0)
        .filter(|n| n.kind() == "navigation_expression")
    else {
        return false;
    };
    let Some((receiver, member)) = nav_parts(callee, source) else {
        return false;
    };
    if member == "request"
        && matches!(
            receiver,
            "AF" | "Alamofire.AF" | "Session.default" | "Alamofire.Session.default"
        )
    {
        return true;
    }
    let recv_node = callee
        .child_by_field_name("target")
        .or_else(|| callee.named_child(0));
    if !URL_SESSION_METHODS.contains(&member) {
        return false;
    }
    if sessions.uncertain.contains(receiver)
        || receiver
            .strip_prefix("self.")
            .is_some_and(|n| sessions.uncertain_members.contains(n))
    {
        unresolved.get_or_insert_with(|| {
            format!(
                "unresolved Swift HTTP client at line {}",
                node.start_position().row + 1
            )
        });
    }
    recv_node.is_some_and(|r| is_url_session_expr(r, source, sessions))
}
