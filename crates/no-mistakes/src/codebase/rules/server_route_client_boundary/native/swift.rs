use super::FileFacts;
use std::collections::HashSet;
use tree_sitter::{Node, Parser};

#[path = "swift_helpers.rs"]
mod helpers;
use helpers::{
    is_client_call, is_dynamic_route_call, is_router_expr, is_server_router_type_name,
    is_url_session_expr, is_url_session_type_name, prop_name, property_type_and_init, text,
    unwrap_type_name,
};

#[derive(Clone, Default)]
struct Bindings {
    visible: HashSet<String>,
    members: HashSet<String>,
}

pub(super) fn extract(source: &str, disabled: bool) -> (FileFacts, Option<String>) {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_swift::LANGUAGE.into())
        .expect("compatible Swift grammar");
    let Some(tree) = parser.parse(source, None) else {
        return (
            FileFacts { disabled, ..Default::default() },
            Some("failed to parse Swift source".into()),
        );
    };
    if tree.root_node().has_error() {
        return (
            FileFacts { disabled, ..Default::default() },
            Some("failed to parse Swift source: syntax error".into()),
        );
    }
    let has_static = !crate::codebase::swift::extract_routes_from_tree(&tree, source).is_empty();
    let mut state = State::default();
    let mut sessions = Bindings::default();
    let mut routers = Bindings::default();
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
    sessions: &mut Bindings,
    routers: &mut Bindings,
    state: &mut State,
) {
    let scoped = matches!(
        node.kind(),
        "function_declaration"
            | "init_declaration"
            | "class_declaration"
            | "lambda_literal"
            | "if_statement"
            | "do_statement"
            | "for_statement"
            | "while_statement"
            | "switch_entry"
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
    sessions: &mut Bindings,
    routers: &mut Bindings,
) {
    let mut bc = node.walk();
    for bound in node.children_by_field_name("bound_identifier", &mut bc) {
        if let Some(name) = text(Some(bound), source) {
            let eq_rhs = bound
                .next_sibling()
                .filter(|s| s.kind() == "=")
                .and_then(|eq| eq.next_named_sibling());
            if let Some(init) = eq_rhs {
                apply_binding(name, None, Some(init), source, sessions, routers);
            }
        }
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        match child.kind() {
            "parameter" => record_param_binding(child, source, sessions, routers),
            "class_body" => {
                sessions.visible.clear();
                routers.visible.clear();
                let mut cc = child.walk();
                for member in child
                    .named_children(&mut cc)
                    .filter(|m| m.kind() == "property_declaration")
                {
                    record_property_binding(member, source, sessions, routers);
                }
                sessions.members.clone_from(&sessions.visible);
                routers.members.clone_from(&routers.visible);
            }
            _ => {}
        }
    }
}

fn record_param_binding(
    param: Node<'_>,
    source: &str,
    sessions: &mut Bindings,
    routers: &mut Bindings,
) {
    let (mut name, mut ty) = (None, None);
    let mut pc = param.walk();
    for part in param.named_children(&mut pc) {
        if part.kind() == "simple_identifier" {
            name = text(Some(part), source);
        } else if let Some(found) = unwrap_type_name(part, source) {
            ty = Some(found);
        }
    }
    let Some(name) = name else { return };
    apply_binding(name, ty, None, source, sessions, routers);
}

fn record_property_binding(
    node: Node<'_>,
    source: &str,
    sessions: &mut Bindings,
    routers: &mut Bindings,
) {
    let Some(name) = prop_name(node, source) else {
        return;
    };
    let (ty, init) = property_type_and_init(node, source);
    apply_binding(name, ty, init, source, sessions, routers);
}

fn apply_binding(
    name: &str,
    ty: Option<&str>,
    init: Option<Node<'_>>,
    source: &str,
    sessions: &mut Bindings,
    routers: &mut Bindings,
) {
    if ty.is_some_and(is_url_session_type_name)
        || init.is_some_and(|expr| is_url_session_expr(expr, source, sessions))
    {
        sessions.visible.insert(name.to_string());
        routers.visible.remove(name);
    } else if ty.is_some_and(is_server_router_type_name)
        || init.is_some_and(|expr| is_router_expr(expr, source, routers))
    {
        routers.visible.insert(name.to_string());
        sessions.visible.remove(name);
    } else {
        sessions.visible.remove(name);
        routers.visible.remove(name);
    }
}
