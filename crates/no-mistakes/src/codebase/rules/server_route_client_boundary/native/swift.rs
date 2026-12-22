use super::FileFacts;
use std::collections::HashSet;
use tree_sitter::{Node, Parser};

#[path = "swift_values.rs"]
mod values;
use values::is_client_call;
#[path = "swift_helpers.rs"]
mod helpers;
use helpers::{
    is_dynamic_route_call, is_router_expr, is_server_router_type_name,
    is_url_session_expr, is_url_session_type_name, prop_name, property_type_and_init, text,
    unwrap_type_name,
};

#[derive(Clone, Default)]
struct Bindings {
    visible: HashSet<String>,
    uncertain: HashSet<String>,
    uncertain_members: HashSet<String>,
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
    let (unresolved_receiver_line, error) = state.unresolved.unzip();
    (
        FileFacts {
            unresolved_receiver_line,
            has_server_route_shape: has_static || state.has_dynamic_route,
            client_call_lines: state.client_lines,
            disabled,
            ..Default::default()
        },
        error,
    )
}

#[derive(Default)]
struct State {
    unresolved: Option<(usize, String)>,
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
    if node.kind() == "if_statement" {
        let (mut s, mut r) = (sessions.clone(), routers.clone());
        collect_scope_bindings(node, source, &mut s, &mut r);
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "else" {
                s.clone_from(sessions);
                r.clone_from(routers);
            } else if child.is_named() {
                walk(child, source, &mut s, &mut r, state);
            }
        }
        return;
    }
    let scoped = matches!(
        node.kind(),
        "function_declaration"
            | "init_declaration"
            | "class_declaration"
            | "lambda_literal"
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
            if is_client_call(node, source, active_s, &mut state.unresolved) {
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

#[path = "swift_bindings.rs"]
mod bindings;
use bindings::{collect_scope_bindings, record_property_binding};
