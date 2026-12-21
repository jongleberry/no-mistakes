use super::FileFacts;
use std::collections::HashSet;
use tree_sitter::{Node, Parser};

const URL_SESSION_METHODS: &[&str] = &[
    "data", "dataTask", "download", "downloadTask", "upload", "uploadTask", "bytes",
];
const ROUTE_VERBS: &[&str] = &["get", "post", "put", "patch", "delete", "head", "on"];
const SERVER_ROUTERS: &[&str] = &[
    "Application", "RoutesBuilder", "Router", "RouterGroup",
    "Vapor.Application", "Vapor.RoutesBuilder", "Hummingbird.Router",
];

pub(super) fn extract(source: &str, disabled: bool) -> (FileFacts, Option<String>) {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_swift::LANGUAGE.into())
        .expect("compatible Swift grammar");
    let Some(tree) = parser.parse(source, None) else {
        return (FileFacts { disabled, ..Default::default() }, Some("failed to parse Swift source".into()));
    };
    if tree.root_node().has_error() {
        return (
            FileFacts { disabled, ..Default::default() },
            Some("failed to parse Swift source: syntax error".into()),
        );
    }
    let has_static = !crate::codebase::swift::extract_routes_from_tree(&tree, source).is_empty();
    let mut state = State::default();
    let mut sessions = HashSet::new();
    let mut routers = HashSet::new();
    walk(tree.root_node(), source, &mut sessions, &mut routers, &mut state);
    state.client_lines.sort_unstable();
    state.client_lines.dedup();
    (
        FileFacts {
            has_server_route_shape: has_static || state.has_dynamic_route,
            client_call_lines: state.client_lines,
            disabled,
        },
        None,
    )
}

#[derive(Default)]
struct State {
    has_dynamic_route: bool,
    client_lines: Vec<usize>,
}

fn walk(
    node: Node<'_>,
    source: &str,
    sessions: &mut HashSet<String>,
    routers: &mut HashSet<String>,
    state: &mut State,
) {
    let scoped = matches!(
        node.kind(),
        "function_declaration" | "init_declaration" | "class_declaration" | "lambda_literal"
    );
    let (mut inner_s, mut inner_r);
    let (active_s, active_r) = if scoped {
        inner_s = sessions.clone();
        inner_r = routers.clone();
        collect_scope_bindings(node, source, &mut inner_s, &mut inner_r);
        (&mut inner_s, &mut inner_r)
    } else {
        (sessions, routers)
    };
    match node.kind() {
        "property_declaration" => record_property_binding(node, source, active_s, active_r),
        "call_expression" => {
            if is_client_call(node, source, active_s) {
                state.client_lines.push(node.start_position().row + 1);
            }
            if is_dynamic_route_call(node, source, active_r) {
                state.has_dynamic_route = true;
            }
        }
        _ => {}
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        walk(child, source, active_s, active_r, state);
    }
}

fn collect_scope_bindings(
    node: Node<'_>,
    source: &str,
    sessions: &mut HashSet<String>,
    routers: &mut HashSet<String>,
) {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor).filter(|c| c.kind() == "parameter") {
        let (mut name, mut ty) = (None, None);
        let mut pc = child.walk();
        for part in child.named_children(&mut pc) {
            if part.kind() == "simple_identifier" {
                name = source.get(part.byte_range()).map(str::trim);
            } else if part.kind() == "user_type" {
                ty = source.get(part.byte_range()).map(str::trim);
            }
        }
        if let (Some(name), Some(ty)) = (name, ty) {
            if matches!(ty, "URLSession" | "Foundation.URLSession") {
                sessions.insert(name.to_string());
            } else if SERVER_ROUTERS.contains(&ty) {
                routers.insert(name.to_string());
            }
        }
    }
}

fn record_property_binding(
    node: Node<'_>,
    source: &str,
    sessions: &mut HashSet<String>,
    routers: &mut HashSet<String>,
) {
    let text = source.get(node.byte_range()).unwrap_or_default();
    let Some(name) = prop_name(node, source) else {
        return;
    };
    if text.contains("URLSession") {
        sessions.insert(name.to_string());
    } else if SERVER_ROUTERS
        .iter()
        .any(|ty| text.contains(&format!(": {ty}")) || text.contains(&format!("{ty}(")))
    {
        routers.insert(name.to_string());
    }
}

fn is_client_call(node: Node<'_>, source: &str, sessions: &HashSet<String>) -> bool {
    let Some((receiver, member)) = call_nav_parts(node, source) else {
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
    URL_SESSION_METHODS.contains(&member)
        && (matches!(receiver, "URLSession.shared" | "Foundation.URLSession.shared")
            || sessions.contains(receiver)
            || receiver.starts_with("URLSession(")
            || receiver.starts_with("Foundation.URLSession("))
}

fn is_dynamic_route_call(node: Node<'_>, source: &str, routers: &HashSet<String>) -> bool {
    call_nav_parts(node, source)
        .is_some_and(|(receiver, member)| ROUTE_VERBS.contains(&member) && routers.contains(receiver))
}

fn call_nav_parts<'a>(node: Node<'_>, source: &'a str) -> Option<(&'a str, &'a str)> {
    let callee = node.named_child(0).filter(|n| n.kind() == "navigation_expression")?;
    let recv = callee.child_by_field_name("target").or_else(|| callee.named_child(0))?;
    let suffix = callee.child_by_field_name("suffix").or_else(|| callee.named_child(1))?;
    let receiver = source.get(recv.byte_range())?.trim();
    let member = source.get(suffix.byte_range())?.trim().trim_start_matches('.');
    Some((receiver, member))
}

fn prop_name<'a>(node: Node<'_>, source: &'a str) -> Option<&'a str> {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor).filter(|c| c.kind() == "pattern") {
        let mut pc = child.walk();
        if let Some(id) = child.named_children(&mut pc).find(|n| n.kind() == "simple_identifier") {
            return source.get(id.byte_range()).map(str::trim);
        };
    }
    None
}
