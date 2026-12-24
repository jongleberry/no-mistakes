use super::FileFacts;
use tree_sitter::Node;

#[path = "csharp_bindings.rs"]
mod bindings;
#[path = "csharp_helpers.rs"]
mod helpers;

use bindings::{collect_declared_bindings, collect_foreach_binding, collect_var_decl_bindings, Bindings};
use helpers::{
    collect_file_context, has_aspnet_controller_identity, is_http_route_attribute, is_short_type, text,
    FileContext,
};

#[path = "csharp_factory.rs"]
mod factory;
use factory::receiver;

const MINIMAL_ROUTES: &[&str] = &["MapGet", "MapPost", "MapPut", "MapPatch", "MapDelete", "MapMethods"];
const SHARED_METHODS: &[&str] = &[
    "GetAsync", "PostAsync", "PutAsync", "PatchAsync", "DeleteAsync", "SendAsync", "Send",
];
const HTTP_METHODS: &[&str] = &[
    "GetFromJsonAsync", "PostAsJsonAsync", "PutAsJsonAsync", "PatchAsJsonAsync",
    "GetStringAsync", "GetByteArrayAsync", "GetStreamAsync",
];

pub(super) fn extract(source: &str, disabled: bool) -> (FileFacts, Option<String>) {
    let conditional = no_mistakes_csharp::analyze(source);
    let Some(tree) = no_mistakes_csharp::parse_conditional(&conditional) else {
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
    let ctx = collect_file_context(tree.root_node(), source, &conditional);
    let mut state = State {
        client_evidence: super::receiver::mentions_client(tree.root_node(), source, false),
        ..State::default()
    };
    let mut env = Bindings::default();
    bindings::index(tree.root_node(), source, std::sync::Arc::make_mut(&mut env.types), "");
    walk(tree.root_node(), source, &ctx, &mut env, &mut state);
    state.client_lines.sort_unstable();
    state.client_lines.dedup();
    let error = state.unresolved.first().map(|(_, reason)| reason.clone());
    (
        FileFacts {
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
        } else if !matches!(node.kind(), "block" | "using_statement" | "foreach_statement") {
            collect_declared_bindings(node, source, &mut inner);
        }
        &mut inner
    } else {
        env
    };
    match node.kind() {
        "local_declaration_statement" | "using_statement" => collect_var_decl_bindings(node, source, active),
        "foreach_statement" => collect_foreach_binding(node, source, active),
        "attribute" if is_http_route_attribute(node, source, ctx, active.in_aspnet_controller) => {
            state.has_route = true;
        }
        "attribute" if is_http_route_attribute(node, source, ctx, true) => {
            state.mvc_attribute_lines.push(node.start_position().row + 1);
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
    let specific = HTTP_METHODS.contains(&method);
    (specific || SHARED_METHODS.contains(&method))
        && func.child_by_field_name("expression").is_some_and(|r| {
            let result = receiver(r, source, bindings, false);
            if result == super::Receiver::Unresolved
                && !(specific && state.client_evidence || factory::possible_client(r, source, bindings))
            {
                return false;
            }
            result.report(&mut state.unresolved, r.start_position().row + 1, || {
                "C# HTTP client".to_owned()
            })
        })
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
    let result = receiver(recv, source, bindings, true);
    if result == super::Receiver::Unresolved
        && !node
            .child_by_field_name("arguments")
            .is_some_and(|args| args.named_child_count() >= 2)
    {
        return;
    }
    state.unresolved_route |= result == super::Receiver::Unresolved;
    state.has_route |= result.report(&mut state.unresolved, recv.start_position().row + 1, || {
        format!("C# route receiver '{}'", text(Some(recv), source).unwrap_or_default())
    });
}

#[path = "csharp_lambda.rs"]
mod lambda;
use lambda::collect_lambda_params;
