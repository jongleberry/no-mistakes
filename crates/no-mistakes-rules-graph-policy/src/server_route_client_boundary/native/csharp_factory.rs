use super::super::Receiver;
use super::{bindings::type_name, helpers::ROUTER_TYPES, text, Bindings, Node};

pub(super) fn receiver(
    node: Node<'_>,
    source: &str,
    bindings: &Bindings,
    router: bool,
) -> Receiver {
    let ty = resolve(node, source, bindings);
    let known = if router {
        ty.is_some_and(|t| ROUTER_TYPES.contains(&t))
    } else {
        ty == Some("HttpClient")
    };
    Receiver::classify(known, ty.is_some())
}

pub(super) fn resolve<'a>(
    node: Node<'_>,
    source: &'a str,
    bindings: &'a Bindings,
) -> Option<&'a str> {
    match node.kind() {
        "this" | "this_expression" => bindings.owner.as_deref(),
        "identifier" => {
            let name = text(Some(node), source)?;
            if let Some(local) = bindings.visible.get(name) {
                return local.as_deref();
            }
            bindings.types.member(bindings.owner.as_deref()?, name)
        }
        "member_access_expression" => {
            let target = node.child_by_field_name("expression")?;
            let owner = target_type(target, source, bindings)?;
            let member = text(node.child_by_field_name("name"), source)?;
            bindings.types.member(owner, member)
        }
        "parenthesized_expression" | "equals_value_clause" => {
            resolve(node.named_child(0)?, source, bindings)
        }
        "object_creation_expression" | "cast_expression" => {
            text(node.child_by_field_name("type"), source).and_then(type_name)
        }
        "invocation_expression" => {
            call_type(node.child_by_field_name("function")?, source, bindings)
        }
        _ => None,
    }
}

fn target_type<'a>(target: Node<'_>, source: &'a str, bindings: &'a Bindings) -> Option<&'a str> {
    let raw = text(Some(target), source)?;
    if raw == "this" {
        return bindings.owner.as_deref();
    }
    if raw == "base" {
        return bindings.types.base(bindings.owner.as_deref()?);
    }
    if let Some(value) = resolve(target, source, bindings) {
        return Some(
            bindings
                .types
                .lookup(bindings.owner.as_deref(), value)
                .unwrap_or(value),
        );
    }
    {
        // Static access must name a type in this file. A shadowing local wins.
        if !matches!(target.kind(), "identifier" | "member_access_expression")
            || bindings.visible.contains_key(raw.split('.').next()?)
        {
            return None;
        }
        bindings
            .types
            .lookup(bindings.owner.as_deref(), type_name(raw)?)
    }
}

fn call_type<'a>(func: Node<'_>, source: &'a str, bindings: &'a Bindings) -> Option<&'a str> {
    let name = func.child_by_field_name("name").unwrap_or(func);
    if name.kind() == "generic_name"
        && matches!(
            text(name.named_child(0), source),
            Some("GetService" | "GetRequiredService")
        )
    {
        return text(name.named_child(1)?.named_child(0), source).and_then(type_name);
    }
    let method = text(Some(name), source)?;
    let Some(target) = func.child_by_field_name("expression") else {
        return bindings.types.member(bindings.owner.as_deref()?, method);
    };
    if text(Some(target), source).and_then(type_name) == Some("WebApplication") {
        match method {
            "Create" | "Build" => return Some("WebApplication"),
            "CreateBuilder" | "CreateSlimBuilder" | "CreateEmptyBuilder" => {
                return Some("WebApplicationBuilder")
            }
            _ => {}
        }
    }
    let owner = target_type(target, source, bindings)?;
    match (owner, method) {
        ("IHttpClientFactory", "CreateClient") => Some("HttpClient"),
        ("WebApplicationBuilder", "Build") => Some("WebApplication"),
        ("IApplicationBuilder", "UseRouting") => Some(owner),
        _ if ROUTER_TYPES.contains(&owner) && convention(method) => Some(owner),
        _ => bindings.types.member(owner, method),
    }
}

fn convention(method: &str) -> bool {
    matches!(
        method,
        "MapGroup" | "UseRouting" | "CacheOutput" | "AllowAnonymous"
    ) || [
        "With",
        "Require",
        "Disable",
        "AddEndpointFilter",
        "Produces",
        "Accepts",
        "ExcludeFromDescription",
    ]
    .iter()
    .any(|prefix| method.starts_with(prefix))
}

// A factory that we cannot type still supplies client evidence. A resolved
// return type takes precedence, including an unrelated custom CreateClient.
pub(super) fn possible_client(node: Node<'_>, source: &str, bindings: &Bindings) -> bool {
    match node.kind() {
        "invocation_expression" => node.child_by_field_name("function").is_some_and(|func| {
            text(func.child_by_field_name("name").or(Some(func)), source) == Some("CreateClient")
        }),
        "identifier" => {
            text(Some(node), source).is_some_and(|name| bindings.possible_clients.contains(name))
        }
        "parenthesized_expression" | "equals_value_clause" => node
            .named_child(0)
            .is_some_and(|inner| possible_client(inner, source, bindings)),
        "member_access_expression" => {
            let Some(target) = node.child_by_field_name("expression") else {
                return false;
            };
            // Only an unknown owner can be a peer. A typed non-peer with a
            // similarly named member must not inherit this type's client.
            target_type(target, source, bindings).is_none()
                && bindings
                    .owner
                    .as_deref()
                    .zip(text(node.child_by_field_name("name"), source))
                    .is_some_and(|(owner, name)| {
                        bindings.types.member(owner, name) == Some("HttpClient")
                    })
        }
        _ => false,
    }
}
