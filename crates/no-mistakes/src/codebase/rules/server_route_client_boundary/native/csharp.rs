use super::FileFacts;
use tree_sitter::Node;

#[path = "csharp_bindings.rs"]
mod bindings;
#[path = "csharp_helpers.rs"]
mod helpers;

use bindings::{collect_declared_bindings, classify_typed, collect_var_decl_bindings, Bindings};
use helpers::{
    collect_file_context, has_aspnet_controller_identity, is_http_route_attribute, is_router_expr,
    is_short_type, is_this_member, text, FileContext,
};

#[path = "csharp_factory.rs"]
mod factory;
use factory::{is_http_client_init, unknown_client};

const MINIMAL_ROUTES: &[&str] = &[
    "MapGet", "MapPost", "MapPut", "MapPatch", "MapDelete", "MapMethods",
];
const CLIENT_METHODS: &[&str] = &[
    "GetAsync", "PostAsync", "PutAsync", "PatchAsync", "DeleteAsync", "GetFromJsonAsync",
    "PostAsJsonAsync", "PutAsJsonAsync", "PatchAsJsonAsync", "GetStringAsync",
    "GetByteArrayAsync", "GetStreamAsync", "SendAsync", "Send",
];

pub(super) fn extract(source: &str, disabled: bool) -> (FileFacts, Option<String>) {
    let Some(tree) = crate::codebase::dotnet::csharp_http::parse_csharp(source) else {
        return (
            FileFacts { disabled, ..Default::default() },
            Some("failed to parse C# source".into()),
        );
    };
    if tree.root_node().has_error() {
        return (
            FileFacts { disabled, ..Default::default() },
            Some("failed to parse C# source: syntax error".into()),
        );
    }
    let ctx = collect_file_context(tree.root_node(), source);
    let (mut state, mut env) = (State::default(), Bindings::default());
    walk(tree.root_node(), source, &ctx, &mut env, &mut state);
    state.client_lines.sort_unstable();
    state.client_lines.dedup();
    (
        FileFacts {
            has_server_route_shape: state.has_route,
            global_mvc_import: ctx.global_mvc_import,
            needs_mvc_import: state.needs_mvc_import,
            client_call_lines: state.client_lines,
            disabled,
        },
        state.unresolved,
    )
}

#[derive(Default)]
struct State {
    has_route: bool,
    needs_mvc_import: bool,
    unresolved: Option<String>,
    client_lines: Vec<usize>,
}

fn walk(
    node: Node<'_>,
    source: &str,
    ctx: &FileContext,
    env: &mut Bindings,
    state: &mut State,
) {
    let scoped = matches!(
        node.kind(),
        "class_declaration"
            | "record_declaration"
            | "struct_declaration"
            | "method_declaration"
            | "constructor_declaration"
            | "local_function_statement"
            | "lambda_expression"
            | "block"
    );
    let mut inner;
    let active = if scoped {
        inner = env.clone();
        if matches!(node.kind(), "class_declaration" | "record_declaration") {
            inner.in_aspnet_controller = has_aspnet_controller_identity(node, source, ctx);
        }
        if node.kind() == "lambda_expression" {
            collect_lambda_params(node, source, &mut inner);
        } else if node.kind() != "block" {
            collect_declared_bindings(node, source, &mut inner);
        }
        &mut inner
    } else {
        env
    };
    match node.kind() {
        "local_declaration_statement" => collect_var_decl_bindings(node, source, active),
        "attribute" if is_http_route_attribute(node, source, ctx, active.in_aspnet_controller) => {
            state.has_route = true;
        }
        "attribute" if is_http_route_attribute(node, source, ctx, true) => {
            state.needs_mvc_import = true;
        }
        "invocation_expression" => {
            collect_minimal_route(node, source, active, state);
            if is_http_client_call(node, source, active, state) {
                state.client_lines.push(node.start_position().row + 1);
            }
        }
        "object_creation_expression"
            if is_short_type(node.child_by_field_name("type"), source, "HttpRequestMessage") =>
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

fn is_http_client_call(node: Node<'_>, source: &str, bindings: &Bindings, state: &mut State) -> bool {
    let Some(func) = node
        .child_by_field_name("function")
        .filter(|f| f.kind() == "member_access_expression")
    else {
        return false;
    };
    let Some(raw) = text(func.child_by_field_name("name"), source) else {
        return false;
    };
    let method = raw.split('<').next().unwrap_or(raw).trim();
    CLIENT_METHODS.contains(&method)
        && func
            .child_by_field_name("expression")
            .is_some_and(|r| {
                if unknown_client(r, source, bindings) {
                    state.unresolved.get_or_insert_with(|| format!("unresolved C# HTTP client at line {}", r.start_position().row + 1));
                }
                is_http_client_receiver(r, source, bindings)
            })
}

fn is_http_client_receiver(node: Node<'_>, source: &str, bindings: &Bindings) -> bool {
    match node.kind() {
        "identifier" => text(Some(node), source).is_some_and(|n| bindings.visible.clients.contains(n)),
        "member_access_expression" => is_this_member(node, source, &bindings.members.clients)
            || (bindings.owner.as_deref().is_some_and(|owner| text(node.child_by_field_name("expression"), source) == Some(owner))
                && text(node.child_by_field_name("name"), source).is_some_and(|n| bindings.members.clients.contains(n))),
        "parenthesized_expression" => node
            .named_child(0)
            .is_some_and(|c| is_http_client_receiver(c, source, bindings)),
        _ => is_http_client_init(node, source, bindings),
    }
}

fn collect_minimal_route(node: Node<'_>, source: &str, bindings: &Bindings, state: &mut State) {
    let Some(func) = node
        .child_by_field_name("function")
        .filter(|f| f.kind() == "member_access_expression")
    else {
        return;
    };
    if !text(func.child_by_field_name("name"), source).is_some_and(|n| MINIMAL_ROUTES.contains(&n)) {
        return;
    }
    let Some(recv) = func.child_by_field_name("expression") else {
        return;
    };
    if is_router_expr(recv, source, bindings) {
        state.has_route = true;
    } else if let Some(name) = text(Some(recv), source).filter(|n| {
        bindings.visible.unresolved_calls.contains(*n) || has_router_ancestor(recv, source, bindings)
            || (matches!(recv.kind(), "identifier" | "member_access_expression")
                && !factory::declared_receiver(recv, source, bindings))
    }) {
        state.unresolved.get_or_insert_with(|| {
            format!("unresolved C# route receiver '{name}' at line {}", recv.start_position().row + 1)
        });
    }
}

fn has_router_ancestor(node: Node<'_>, source: &str, bindings: &Bindings) -> bool {
    let parent = match node.kind() {
        "invocation_expression" => node.child_by_field_name("function"),
        "member_access_expression" => node.child_by_field_name("expression"),
        "parenthesized_expression" => node.named_child(0),
        _ => None,
    };
    parent.is_some_and(|r| is_router_expr(r, source, bindings) || has_router_ancestor(r, source, bindings))
}

#[path = "csharp_lambda.rs"]
mod lambda;
use lambda::collect_lambda_params;
