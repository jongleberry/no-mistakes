use super::super::Receiver;
use super::{
    helpers::{is_server_router_type_name, is_url_session_type_name, nav_parts, text, ROUTE_VERBS},
    Bindings, Node, State,
};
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
            let Some(body) = lambda.named_children(&mut cursor).find(|c| c.kind() == "statements") else {
                return false;
            };
            let mut cursor = body.walk();
            return body.named_children(&mut cursor).any(|statement| {
                if statement.kind() == "control_transfer_statement" {
                    statement.child_by_field_name("result").is_some_and(&mut matches)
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

const URL_SESSION_METHODS: &[&str] = &[
    "data",
    "dataTask",
    "download",
    "downloadTask",
    "upload",
    "uploadTask",
    "bytes",
];

pub(super) fn constructor<'a>(node: Node<'_>, source: &'a str) -> Option<&'a str> {
    let raw = match node.kind() {
        "call_expression" => text(node.named_child(0), source)?.trim_end_matches(".init"),
        "navigation_expression" => text(Some(node), source)?.strip_suffix(".shared")?,
        _ => return None,
    };
    (is_url_session_type_name(raw)
        || is_server_router_type_name(raw)
        || matches!(raw, "URL" | "URLRequest" | "Foundation.URL" | "Foundation.URLRequest"))
    .then_some(raw)
}

pub(super) fn resolve<'a>(node: Node<'_>, source: &'a str, env: &'a Bindings) -> Option<&'a str> {
    if let Some(ty) = constructor(node, source) {
        return Some(ty);
    }
    match node.kind() {
        "simple_identifier" => {
            let name = text(Some(node), source)?;
            if let Some(binding) = env.visible.get(name) {
                return binding.as_deref();
            }
            env.types.member(env.owner.as_deref()?, name)
        }
        "self_expression" => env.owner.as_deref(),
        "navigation_expression" => {
            let (raw, member) = nav_parts(node, source)?;
            let target = node.child_by_field_name("target").or_else(|| node.named_child(0))?;
            let owner = match raw {
                "self" | "Self" => env.owner.as_deref()?,
                "super" => env.types.base(env.owner.as_deref()?)?,
                _ => resolve(target, source, env).or_else(|| {
                    let short = raw.rsplit('.').next()?;
                    (env.types.has_type(short) && !env.visible.contains_key(raw.split('.').next()?))
                        .then_some(short)
                })?,
            };
            env.types.member(owner, member)
        }
        "tuple_expression" | "try_expression" | "await_expression" | "postfix_expression" => resolve(node.named_child(0)?, source, env),
        "as_expression" => text(node.named_child(1), source),
        "line_string_literal" | "multi_line_string_literal" => Some("String"),
        "call_expression" | "nil_coalescing_expression" | "ternary_expression" => result_type(node, source, env),
        _ => None,
    }
}

pub(super) fn call(node: Node<'_>, source: &str, env: &Bindings, state: &mut State) {
    let Some(callee) = node.named_child(0).filter(|n| n.kind() == "navigation_expression") else {
        return;
    };
    let Some((raw, member)) = nav_parts(callee, source) else {
        return;
    };
    let line = node.start_position().row + 1;
    if member == "request"
        && matches!(
            raw,
            "AF" | "Alamofire.AF" | "Session.default" | "Alamofire.Session.default"
        )
    {
        state.client_lines.push(line);
        return;
    }
    let router = ROUTE_VERBS.contains(&member);
    if !router && !URL_SESSION_METHODS.contains(&member) {
        return;
    }
    let ty = callee
        .child_by_field_name("target")
        .or_else(|| callee.named_child(0))
        .and_then(|t| resolve(t, source, env));
    let known = if router {
        ty.is_some_and(is_server_router_type_name)
    } else {
        ty.is_some_and(is_url_session_type_name)
    };
    let receiver = Receiver::classify(known, ty.is_some());
    if receiver == Receiver::Unresolved && !plausible(node, member, router, env, source, state.client_evidence) {
        return;
    }
    if router {
        state.unresolved_route |= receiver == Receiver::Unresolved;
        state.has_dynamic_route |=
            receiver.report(&mut state.unresolved, line, || format!("Swift route receiver '{raw}'"));
    } else if receiver.report(&mut state.unresolved, line, || "Swift HTTP client".to_owned()) {
        state.client_lines.push(line);
    }
}

fn result_type<'a>(node: Node<'_>, source: &'a str, env: &'a Bindings) -> Option<&'a str> {
    if let Some(callee) = node.named_child(0).filter(|_| node.kind() == "call_expression") {
        let name = text(Some(callee), source)?.trim_end_matches(".init");
        // A direct nominal initializer such as Cache() can come from another module.
        let initializer = callee.kind() == "simple_identifier" && name.starts_with(char::is_uppercase);
        if env.types.has_type(name) || initializer {
            return Some(name);
        }
        if callee.kind() == "navigation_expression"
            && nav_parts(callee, source).is_some_and(|(_, m)| matches!(m, "group" | "grouped"))
        {
            return resolve(callee.named_child(0)?, source, env).filter(|ty| is_server_router_type_name(ty));
        }
    }
    let mut ty = None;
    let mut unknown = false;
    let known = any_result(node, |expr| {
        ty = resolve(expr, source, env);
        unknown |= ty.is_none();
        ty.is_some_and(|t| is_server_router_type_name(t) || is_url_session_type_name(t))
    });
    if unknown && !known {
        None
    } else {
        ty
    }
}

fn plausible(node: Node<'_>, member: &str, router: bool, env: &Bindings, source: &str, client: bool) -> bool {
    use crate::codebase::swift::{labeled_args, trailing_closure};
    let args = labeled_args(node, source);
    let Some((label, value)) = args.first() else {
        return false;
    };
    if router {
        return trailing_closure(node).is_some()
            || args.iter().skip(1).any(|(key, handler)| {
                key.as_deref() == Some("use")
                    || (key.is_none()
                        && matches!(
                            handler.kind(),
                            "lambda_literal" | "simple_identifier" | "navigation_expression"
                        ))
            });
    }
    client
        && matches!(member, "data" | "upload" | "download")
        && matches!(label.as_deref(), Some("from" | "for" | "with"))
        && matches!(
            resolve(*value, source, env),
            Some("URL" | "URLRequest" | "Foundation.URL" | "Foundation.URLRequest")
        )
}
