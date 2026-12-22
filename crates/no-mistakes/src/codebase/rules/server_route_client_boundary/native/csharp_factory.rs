use super::{is_short_type, is_this_member, text, Bindings, Node};

pub(super) fn unknown_client(node: Node<'_>, source: &str, bindings: &Bindings) -> bool {
    if node.kind() == "identifier" {
        return text(Some(node), source)
            .is_some_and(|n| bindings.visible.unknown_clients.contains(n));
    }
    let Some(f) = node.child_by_field_name("function") else {
        return false;
    };
    let name = if f.kind() == "member_access_expression" {
        f.child_by_field_name("name").unwrap_or(f)
    } else {
        f
    };
    // Shared verbs such as DeleteAsync are insufficient evidence on their own.
    if name.kind() == "generic_name" {
        return matches!(
            text(name.named_child(0), source),
            Some("GetService" | "GetRequiredService")
        ) && is_short_type(
            name.named_child(1).and_then(|args| args.named_child(0)),
            source,
            "HttpClient",
        );
    }
    if matches!(
        text(Some(name), source),
        Some("MakeClient" | "MakeHttpClient" | "GetHttpClient")
    ) {
        return true;
    }
    text(Some(name), source) == Some("CreateClient")
        && (f.kind() == "identifier"
            || f.child_by_field_name("expression").is_some_and(|r| {
                !is_http_factory_receiver(r, source, bindings)
                    && !declared_receiver(r, source, bindings)
            }))
}

pub(super) fn is_http_client_init(node: Node<'_>, source: &str, bindings: &Bindings) -> bool {
    match node.kind() {
        "object_creation_expression" => {
            is_short_type(node.child_by_field_name("type"), source, "HttpClient")
        }
        "invocation_expression" => node
            .child_by_field_name("function")
            .filter(|f| f.kind() == "member_access_expression")
            .is_some_and(|f| {
                text(f.child_by_field_name("name"), source) == Some("CreateClient")
                    && f.child_by_field_name("expression")
                        .is_some_and(|r| is_http_factory_receiver(r, source, bindings))
            }),
        "equals_value_clause" | "parenthesized_expression" => node
            .named_child(0)
            .is_some_and(|c| is_http_client_init(c, source, bindings)),
        _ => false,
    }
}

pub(super) fn is_http_factory_receiver(node: Node<'_>, source: &str, bindings: &Bindings) -> bool {
    match node.kind() {
        "invocation_expression" => node
            .child_by_field_name("function")
            .and_then(|f| f.child_by_field_name("name"))
            .filter(|n| n.kind() == "generic_name")
            .is_some_and(|n| {
                matches!(
                    text(n.named_child(0), source),
                    Some("GetService" | "GetRequiredService")
                ) && is_short_type(
                    n.named_child(1).and_then(|args| args.named_child(0)),
                    source,
                    "IHttpClientFactory",
                )
            }),
        "identifier" => {
            text(Some(node), source).is_some_and(|n| bindings.visible.factories.contains(n))
        }
        "member_access_expression" => is_this_member(node, source, &bindings.members.factories),
        "parenthesized_expression" => node
            .named_child(0)
            .is_some_and(|c| is_http_factory_receiver(c, source, bindings)),
        _ => false,
    }
}

pub(super) fn declared_receiver(node: Node<'_>, source: &str, bindings: &Bindings) -> bool {
    match node.kind() {
        "identifier" => text(Some(node), source).is_some_and(|n| bindings.visible.declared.contains(n)),
        "member_access_expression" => is_this_member(node, source, &bindings.members.declared),
        "parenthesized_expression" => node.named_child(0).is_some_and(|r| declared_receiver(r, source, bindings)),
        "object_creation_expression" => true,
        _ => false,
    }
}

// None means the call has client evidence but the receiver type is unresolved.
pub(super) fn client_receiver(node: Node<'_>, source: &str, bindings: &Bindings) -> Option<bool> {
    match node.kind() {
        "member_access_expression" => client_member(node, source, bindings),
        "parenthesized_expression" => client_receiver(node.named_child(0)?, source, bindings),
        _ if unknown_client(node, source, bindings) => None,
        "identifier" => Some(bindings.visible.clients.contains(text(Some(node), source)?)),
        _ => Some(is_http_client_init(node, source, bindings)),
    }
}

fn client_member(node: Node<'_>, source: &str, bindings: &Bindings) -> Option<bool> {
    let name = text(node.child_by_field_name("name"), source)?;
    if !bindings.members.clients.contains(name) {
        return Some(false);
    }
    let receiver = node.child_by_field_name("expression")?;
    let owner = text(Some(receiver), source)?;
    if owner == "this" || Some(owner) == bindings.owner.as_deref() {
        return Some(true);
    }
    if bindings.static_clients.contains(name) {
        return Some(false);
    }
    if bindings.visible.peers.contains(owner) {
        return Some(true);
    }
    declared_receiver(receiver, source, bindings).then_some(false)
}
