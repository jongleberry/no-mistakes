use super::FileFacts;
use tree_sitter::Node;

#[path = "csharp_bindings.rs"]
mod bindings;
#[path = "csharp_helpers.rs"]
mod helpers;

use bindings::{
    collect_declared_bindings, collect_foreach_binding, collect_var_decl_bindings, Bindings,
};
use helpers::{
    collect_file_context, has_aspnet_controller_identity, is_http_route_attribute, is_short_type,
    text, FileContext,
};

#[path = "csharp_factory.rs"]
mod factory;

pub(super) fn extract(source: &str, disabled: bool) -> (FileFacts, Option<String>) {
    let Some(tree) = no_mistakes_core::codebase::dotnet::csharp_http::parse_csharp(source) else {
        return (
            FileFacts {
                disabled,
                ..Default::default()
            },
            Some("failed to parse C# source".into()),
        );
    };
    if tree.root_node().has_error() {
        return (
            FileFacts {
                disabled,
                ..Default::default()
            },
            Some("failed to parse C# source: syntax error".into()),
        );
    }
    let ctx = collect_file_context(tree.root_node(), source);
    let mut state = State {
        client_evidence: super::receiver::mentions_client(tree.root_node(), source, false),
        ..State::default()
    };
    let mut env = Bindings::default();
    bindings::index(
        tree.root_node(),
        source,
        std::sync::Arc::make_mut(&mut env.types),
        "",
    );
    walk(tree.root_node(), source, &ctx, &mut env, &mut state);
    state.client_lines.sort_unstable();
    state.client_lines.dedup();
    let error = state.unresolved.first().map(|(_, reason)| reason.clone());
    (
        FileFacts {
            client_exports: Vec::new(),
            client_results: Vec::new(),
            pending_clients: Vec::new(),
            unresolved_route: state.unresolved_route,
            unresolved_receivers: state.unresolved,
            has_server_route_shape: state.has_route,
            global_mvc_import: ctx.global_mvc_import,
            mvc_attribute_lines: state.mvc_attribute_lines,
            client_call_lines: state.client_lines,
            disabled,
        },
        error,
    )
}

#[derive(Default)]
struct State {
    client_evidence: bool,
    has_route: bool,
    mvc_attribute_lines: Vec<usize>,
    unresolved_route: bool,
    unresolved: Vec<(usize, String)>,
    client_lines: Vec<usize>,
}

fn walk(node: Node<'_>, source: &str, ctx: &FileContext, env: &mut Bindings, state: &mut State) {
    let scoped = bindings::is_owner(node)
        || matches!(
            node.kind(),
            "method_declaration"
                | "constructor_declaration"
                | "local_function_statement"
                | "lambda_expression"
                | "block"
                | "using_statement"
                | "foreach_statement"
        );
    let mut inner;
    let active = if scoped {
        inner = env.clone();
        if bindings::is_owner(node) {
            inner.in_aspnet_controller = has_aspnet_controller_identity(node, source, ctx);
        }
        if node.kind() == "lambda_expression" {
            collect_lambda_params(node, source, &mut inner);
        } else if !matches!(
            node.kind(),
            "block" | "using_statement" | "foreach_statement"
        ) {
            collect_declared_bindings(node, source, &mut inner);
        }
        &mut inner
    } else {
        env
    };
    match node.kind() {
        "local_declaration_statement" | "using_statement" => {
            collect_var_decl_bindings(node, source, active);
        }
        "foreach_statement" => collect_foreach_binding(node, source, active),
        "attribute" if is_http_route_attribute(node, source, ctx, active.in_aspnet_controller) => {
            state.has_route = true;
        }
        "attribute" if is_http_route_attribute(node, source, ctx, true) => {
            state
                .mvc_attribute_lines
                .push(node.start_position().row + 1);
        }
        "invocation_expression" => {
            collect_minimal_route(node, source, active, state);
            if is_http_client_call(node, source, active, state) {
                state.client_lines.push(node.start_position().row + 1);
            }
        }
        "object_creation_expression"
            if is_short_type(
                node.child_by_field_name("type"),
                source,
                "HttpRequestMessage",
            ) =>
        {
            state.client_lines.push(node.start_position().row + 1);
        }
        _ => {}
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        walk(child, source, ctx, active, state);
    }
}

#[path = "csharp_lambda.rs"]
mod lambda;
use lambda::{collect_lambda_params, collect_minimal_route, is_http_client_call};
