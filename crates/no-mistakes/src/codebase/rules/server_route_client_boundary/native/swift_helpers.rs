use tree_sitter::Node;

pub(super) const SERVER_ROUTERS: &[&str] = &[
    "Application",
    "RoutesBuilder",
    "Router",
    "RouterGroup",
    "Vapor.Application",
    "Vapor.RoutesBuilder",
    "Hummingbird.Router",
];

pub(super) fn unwrap_type_name<'a>(node: Node<'_>, source: &'a str) -> Option<&'a str> {
    match node.kind() {
        "user_type" => text(Some(node), source),
        "optional_type" | "implicitly_unwrapped_optional_type" | "type_annotation" => {
            let mut cursor = node.walk();
            let found = node
                .named_children(&mut cursor)
                .find_map(|child| unwrap_type_name(child, source));
            found
        }
        _ => None,
    }
}

pub(super) fn is_url_session_type_name(ty: &str) -> bool {
    matches!(ty, "URLSession" | "Foundation.URLSession")
}

pub(super) fn is_server_router_type_name(ty: &str) -> bool {
    let base = ty.split_once('<').map_or(ty, |(name, _)| name.trim_end());
    SERVER_ROUTERS.contains(&base)
}

pub(super) fn is_url_session_expr(
    node: Node<'_>,
    source: &str,
    sessions: &super::Bindings,
) -> bool {
    match node.kind() {
        "simple_identifier" => text(Some(node), source).is_some_and(|n| sessions.visible.contains(n)),
        "navigation_expression" => {
            let Some((recv, member)) = nav_parts(node, source) else {
                return false;
            };
            (member == "shared" && matches!(recv, "URLSession" | "Foundation.URLSession"))
                || (recv == "self" && sessions.members.contains(member))
        }
        "call_expression" => node.named_child(0).is_some_and(|callee| {
            matches!(
                text(Some(callee), source),
                Some("URLSession" | "Foundation.URLSession")
            )
        }),
        "tuple_expression" | "try_expression" | "await_expression" | "as_expression" => {
            node.named_child(0)
                .is_some_and(|c| is_url_session_expr(c, source, sessions))
        }
        _ => false,
    }
}

pub(super) fn is_router_expr(node: Node<'_>, source: &str, routers: &super::Bindings) -> bool {
    match node.kind() {
        "simple_identifier" => text(Some(node), source).is_some_and(|n| routers.visible.contains(n)),
        "navigation_expression" => nav_parts(node, source)
            .is_some_and(|(recv, member)| recv == "self" && routers.members.contains(member)),
        "call_expression" => node.named_child(0).is_some_and(|callee| {
            if text(Some(callee), source).is_some_and(is_server_router_type_name) {
                return true;
            }
            if callee.kind() == "navigation_expression" {
                let recv = callee
                    .child_by_field_name("target")
                    .or_else(|| callee.named_child(0));
                let suffix = callee
                    .child_by_field_name("suffix")
                    .or_else(|| callee.named_child(1));
                let member = text(suffix, source).map(|s| s.trim_start_matches('.'));
                if matches!(member, Some("grouped" | "group"))
                    && recv.is_some_and(|r| is_router_expr(r, source, routers))
                {
                    return true;
                }
            }
            false
        }),
        "tuple_expression" | "try_expression" | "await_expression" | "as_expression" => {
            node.named_child(0)
                .is_some_and(|c| is_router_expr(c, source, routers))
        }
        _ => false,
    }
}

pub(super) fn property_type_and_init<'a>(
    node: Node<'a>,
    source: &'a str,
) -> (Option<&'a str>, Option<Node<'a>>) {
    let mut ty = None;
    let mut init = None;
    let mut saw_eq = false;
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "=" {
            saw_eq = true;
            continue;
        }
        if !child.is_named() {
            continue;
        }
        if !saw_eq {
            if child.kind() == "type_annotation" {
                ty = unwrap_type_name(child, source);
            } else if child.kind() == "pattern" {
                let mut pc = child.walk();
                for part in child.named_children(&mut pc) {
                    if part.kind() == "type_annotation" {
                        ty = unwrap_type_name(part, source);
                    }
                }
            }
        } else if init.is_none() {
            init = Some(child);
        }
    }
    (ty, init)
}

pub(super) fn nav_parts<'a>(node: Node<'_>, source: &'a str) -> Option<(&'a str, &'a str)> {
    let recv = node
        .child_by_field_name("target")
        .or_else(|| node.named_child(0))?;
    let suffix = node
        .child_by_field_name("suffix")
        .or_else(|| node.named_child(1))?;
    let receiver = text(Some(recv), source)?;
    let member = text(Some(suffix), source)?.trim_start_matches('.');
    Some((receiver, member))
}

pub(super) fn prop_name<'a>(node: Node<'_>, source: &'a str) -> Option<&'a str> {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "simple_identifier" {
            return text(Some(child), source);
        }
        if child.kind() == "pattern" {
            let mut pc = child.walk();
            let found = child
                .named_children(&mut pc)
                .find(|n| n.kind() == "simple_identifier");
            if let Some(id) = found {
                return text(Some(id), source);
            }
        }
    }
    None
}

const URL_SESSION_METHODS: &[&str] = &[
    "data", "dataTask", "download", "downloadTask", "upload", "uploadTask", "bytes",
];
const ROUTE_VERBS: &[&str] = &["get", "post", "put", "patch", "delete", "head", "on"];

pub(super) fn is_client_call(node: Node<'_>, source: &str, sessions: &super::Bindings) -> bool {
    let Some(callee) = node.named_child(0).filter(|n| n.kind() == "navigation_expression") else {
        return false;
    };
    let Some((receiver, member)) = nav_parts(callee, source) else {
        return false;
    };
    if member == "request"
        && matches!(receiver, "AF" | "Alamofire.AF" | "Session.default" | "Alamofire.Session.default")
    {
        return true;
    }
    let recv_node = callee.child_by_field_name("target").or_else(|| callee.named_child(0));
    URL_SESSION_METHODS.contains(&member)
        && recv_node.is_some_and(|r| is_url_session_expr(r, source, sessions))
}

pub(super) fn is_dynamic_route_call(node: Node<'_>, source: &str, routers: &super::Bindings) -> bool {
    let Some(callee) = node.named_child(0).filter(|n| n.kind() == "navigation_expression") else {
        return false;
    };
    let Some((_, member)) = nav_parts(callee, source) else {
        return false;
    };
    let recv_node = callee.child_by_field_name("target").or_else(|| callee.named_child(0));
    ROUTE_VERBS.contains(&member) && recv_node.is_some_and(|r| is_router_expr(r, source, routers))
}

pub(super) fn text<'a>(node: Option<Node<'_>>, source: &'a str) -> Option<&'a str> {
    source.get(node?.byte_range()).map(str::trim)
}
