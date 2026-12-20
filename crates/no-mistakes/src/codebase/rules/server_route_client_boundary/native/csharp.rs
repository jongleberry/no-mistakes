use super::FileFacts;
use std::collections::HashSet;
use tree_sitter::Node;

const MINIMAL_ROUTES: &[&str] = &[
    "MapGet", "MapPost", "MapPut", "MapPatch", "MapDelete", "MapMethods",
];
const ROUTE_ATTRS: &[&str] = &[
    "HttpGet", "HttpPost", "HttpPut", "HttpPatch", "HttpDelete", "HttpHead", "HttpOptions",
];
const CLIENT_METHODS: &[&str] = &[
    "GetAsync", "PostAsync", "PutAsync", "PatchAsync", "DeleteAsync", "GetFromJsonAsync",
    "PostAsJsonAsync", "PutAsJsonAsync", "PatchAsJsonAsync", "GetStringAsync",
    "GetByteArrayAsync", "GetStreamAsync", "SendAsync", "Send",
];

pub(super) fn extract(source: &str, disabled: bool) -> (FileFacts, Option<String>) {
    let Some(tree) = crate::codebase::dotnet::csharp_http::parse_csharp(source) else {
        return (FileFacts { disabled, ..Default::default() }, Some("failed to parse C# source".into()));
    };
    if tree.root_node().has_error() {
        return (
            FileFacts { disabled, ..Default::default() },
            Some("failed to parse C# source: syntax error".into()),
        );
    }
    let has_static =
        !crate::codebase::dotnet::csharp_http::extract_http_route_facts_from_tree(&tree, source)
            .is_empty();
    let (mut state, mut clients) = (State::default(), HashSet::new());
    walk(tree.root_node(), source, &mut clients, &mut state);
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

fn walk(node: Node<'_>, source: &str, clients: &mut HashSet<String>, state: &mut State) {
    let scoped = matches!(
        node.kind(),
        "class_declaration" | "record_declaration" | "struct_declaration" | "method_declaration"
            | "constructor_declaration" | "local_function_statement" | "block"
    );
    let mut inner;
    let active = if scoped {
        inner = clients.clone();
        if node.kind() != "block" {
            collect_declared_clients(node, source, &mut inner);
        }
        &mut inner
    } else {
        clients
    };
    match node.kind() {
        "local_declaration_statement" => collect_var_decl_clients(node, source, active),
        "attribute" if is_http_route_attribute(node, source) => state.has_dynamic_route = true,
        "invocation_expression" => {
            if is_minimal_route_call(node, source) {
                state.has_dynamic_route = true;
            }
            if is_http_client_call(node, source, active) {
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
        walk(child, source, active, state);
    }
}

fn collect_declared_clients(node: Node<'_>, source: &str, clients: &mut HashSet<String>) {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        let mut inner = child.walk();
        match child.kind() {
            "parameter_list" => {
                for p in child.named_children(&mut inner).filter(|n| n.kind() == "parameter") {
                    if is_short_type(p.child_by_field_name("type"), source, "HttpClient") {
                        if let Some(name) = text(p.child_by_field_name("name"), source) {
                            clients.insert(name.to_string());
                        }
                    }
                }
            }
            "declaration_list" => {
                for m in child.named_children(&mut inner) {
                    if m.kind() == "field_declaration" {
                        collect_var_decl_clients(m, source, clients);
                    } else if m.kind() == "property_declaration"
                        && is_short_type(m.child_by_field_name("type"), source, "HttpClient")
                    {
                        if let Some(name) = text(m.child_by_field_name("name"), source) {
                            clients.insert(name.to_string());
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

fn collect_var_decl_clients(node: Node<'_>, source: &str, clients: &mut HashSet<String>) {
    let mut cursor = node.walk();
    for decl in node.named_children(&mut cursor).filter(|c| c.kind() == "variable_declaration") {
        let typed = is_short_type(decl.child_by_field_name("type"), source, "HttpClient");
        let mut vc = decl.walk();
        for declarator in decl.named_children(&mut vc).filter(|c| c.kind() == "variable_declarator") {
            let Some(name) = text(
                declarator.child_by_field_name("name").or_else(|| declarator.named_child(0)),
                source,
            ) else {
                continue;
            };
            let init = declarator
                .named_children(&mut declarator.walk())
                .any(|child| is_http_client_init(child, source));
            if typed || init {
                clients.insert(name.to_string());
            } else {
                clients.remove(name);
            }
        }
    }
}

fn is_http_client_init(node: Node<'_>, source: &str) -> bool {
    match node.kind() {
        "object_creation_expression" => is_short_type(node.child_by_field_name("type"), source, "HttpClient"),
        "invocation_expression" => node
            .child_by_field_name("function")
            .and_then(|f| text(f.child_by_field_name("name"), source))
            .is_some_and(|name| name == "CreateClient"),
        "equals_value_clause" => node.named_child(0).is_some_and(|c| is_http_client_init(c, source)),
        _ => false,
    }
}

fn is_http_client_call(node: Node<'_>, source: &str, clients: &HashSet<String>) -> bool {
    let Some(func) = node.child_by_field_name("function").filter(|f| f.kind() == "member_access_expression") else {
        return false;
    };
    let Some(raw) = text(func.child_by_field_name("name"), source) else {
        return false;
    };
    let method = raw.split('<').next().unwrap_or(raw).trim();
    CLIENT_METHODS.contains(&method)
        && func.child_by_field_name("expression").is_some_and(|r| is_http_client_receiver(r, source, clients))
}

fn is_http_client_receiver(node: Node<'_>, source: &str, clients: &HashSet<String>) -> bool {
    match node.kind() {
        "identifier" => text(Some(node), source).is_some_and(|name| clients.contains(name)),
        "member_access_expression" => text(node.child_by_field_name("name"), source).is_some_and(|name| clients.contains(name)),
        "parenthesized_expression" => node.named_child(0).is_some_and(|c| is_http_client_receiver(c, source, clients)),
        _ => is_http_client_init(node, source),
    }
}

fn is_minimal_route_call(node: Node<'_>, source: &str) -> bool {
    node.child_by_field_name("function")
        .filter(|f| f.kind() == "member_access_expression")
        .and_then(|f| text(f.child_by_field_name("name"), source))
        .is_some_and(|name| MINIMAL_ROUTES.contains(&name))
}

fn is_http_route_attribute(node: Node<'_>, source: &str) -> bool {
    text(node.child_by_field_name("name"), source).is_some_and(|raw| {
        let short = raw.rsplit(['.', ':']).next().unwrap_or(raw);
        ROUTE_ATTRS.contains(&short.strip_suffix("Attribute").unwrap_or(short))
    })
}

fn is_short_type(node: Option<Node<'_>>, source: &str, expected: &str) -> bool {
    text(node, source).is_some_and(|raw| raw.trim_end_matches('?').rsplit(['.', ':']).next() == Some(expected))
}

fn text<'a>(node: Option<Node<'_>>, source: &'a str) -> Option<&'a str> {
    source.get(node?.byte_range()).map(str::trim)
}
