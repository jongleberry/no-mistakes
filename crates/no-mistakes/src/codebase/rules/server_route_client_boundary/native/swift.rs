use super::FileFacts;
use bindings::Bindings;
use tree_sitter::{Node, Parser};

#[path = "swift_helpers.rs"]
mod helpers;
#[path = "swift_values.rs"]
mod values;

pub(super) fn extract(source: &str, disabled: bool) -> (FileFacts, Option<String>) {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_swift::LANGUAGE.into())
        .expect("compatible Swift grammar");
    let Some(tree) = parser.parse(source, None) else {
        return (
            FileFacts {
                disabled,
                ..Default::default()
            },
            Some("failed to parse Swift source".into()),
        );
    };
    if no_mistakes_rule_kernel::syntax::has_syntax_error(tree.root_node()) {
        return (
            FileFacts {
                disabled,
                ..Default::default()
            },
            Some(no_mistakes_rule_kernel::syntax::SWIFT_PARSE_FAILURE.into()),
        );
    }
    let has_static = !crate::codebase::swift::extract_routes_from_tree(&tree, source).is_empty();
    let mut state = State {
        client_evidence: super::receiver::mentions_client(tree.root_node(), source, true),
        ..State::default()
    };
    let mut env = Bindings::default();
    bindings::index(tree.root_node(), source, std::sync::Arc::make_mut(&mut env.types), "");
    walk(tree.root_node(), source, &mut env, &mut state);
    state.client_lines.sort_unstable();
    state.client_lines.dedup();
    let error = state.unresolved.first().map(|(_, reason)| reason.clone());
    (
        FileFacts {
            unresolved_route: state.unresolved_route,
            unresolved_receivers: state.unresolved,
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
    client_evidence: bool,
    unresolved_route: bool,
    unresolved: Vec<(usize, String)>,
    has_dynamic_route: bool,
    client_lines: Vec<usize>,
}

fn walk(node: Node<'_>, source: &str, env: &mut Bindings, state: &mut State) {
    if node.kind() == "if_statement" {
        let mut s = env.clone();
        collect_scope_bindings(node, source, &mut s);
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "else" {
                s.clone_from(env);
            } else if child.is_named() {
                walk(child, source, &mut s, state);
            }
        }
        return;
    }
    let scoped = matches!(
        node.kind(),
        "function_declaration"
            | "init_declaration"
            | "class_declaration"
            | "protocol_declaration"
            | "lambda_literal"
            | "do_statement"
            | "for_statement"
            | "while_statement"
            | "switch_entry"
    );
    let mut inner;
    let active = if scoped {
        inner = env.clone();
        collect_scope_bindings(node, source, &mut inner);
        &mut inner
    } else {
        env
    };
    match node.kind() {
        "property_declaration" => record_property_binding(node, source, active, false),
        "call_expression" => values::call(node, source, active, state),
        _ => {}
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        walk(child, source, active, state);
    }
}

#[path = "swift_bindings.rs"]
mod bindings;
use bindings::{collect_scope_bindings, record_property_binding};
