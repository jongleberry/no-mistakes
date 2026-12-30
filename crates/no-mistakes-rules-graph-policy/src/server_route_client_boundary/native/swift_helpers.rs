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

pub(super) const ROUTE_VERBS: &[&str] = &["get", "post", "put", "patch", "delete", "head", "on"];

pub(super) fn is_non_path_literal(node: Node<'_>) -> bool {
    match node.kind() {
        "integer_literal" | "hex_literal" | "bin_literal" | "oct_literal" | "real_literal"
        | "boolean_literal" | "nil_literal" => true,
        "prefix_expression" => {
            let mut cursor = node.walk();
            let last = node.named_children(&mut cursor).last();
            last.is_some_and(is_non_path_literal)
        }
        "tuple_expression" => {
            node.named_child_count() == 1 && node.named_child(0).is_some_and(is_non_path_literal)
        }
        _ => false,
    }
}

pub(super) fn text<'a>(node: Option<Node<'_>>, source: &'a str) -> Option<&'a str> {
    source.get(node?.byte_range()).map(str::trim)
}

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
            let Some(body) = lambda
                .named_children(&mut cursor)
                .find(|c| c.kind() == "statements")
            else {
                return false;
            };
            let mut cursor = body.walk();
            return body.named_children(&mut cursor).any(|statement| {
                if statement.kind() == "control_transfer_statement" {
                    statement
                        .child_by_field_name("result")
                        .is_some_and(&mut matches)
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
