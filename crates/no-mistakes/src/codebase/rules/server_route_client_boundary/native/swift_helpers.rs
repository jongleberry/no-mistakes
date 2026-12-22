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

pub(super) fn text<'a>(node: Option<Node<'_>>, source: &'a str) -> Option<&'a str> {
    source.get(node?.byte_range()).map(str::trim)
}
