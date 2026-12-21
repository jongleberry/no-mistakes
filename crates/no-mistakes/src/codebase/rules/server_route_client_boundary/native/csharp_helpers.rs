use super::bindings::Bindings;
use std::collections::HashSet;
use tree_sitter::Node;

const ROUTE_ATTRS: &[&str] = &[
    "HttpGet", "HttpPost", "HttpPut", "HttpPatch", "HttpDelete", "HttpHead", "HttpOptions",
];
const CONTROLLER_ATTRS: &[&str] = &["ApiController", "Route", "Controller"];
const ROUTER_TYPES: &[&str] = &["WebApplication", "IEndpointRouteBuilder", "RouteGroupBuilder"];

#[derive(Default)]
pub(super) struct FileContext {
    pub(super) global_mvc_import: bool,
    pub(super) imports_aspnet_mvc: bool,
    pub(super) mvc_aliases: HashSet<String>,
}

pub(super) fn collect_file_context(root: Node<'_>, source: &str) -> FileContext {
    let mut ctx = FileContext::default();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind() == "using_directive" {
            record_using_directive(node, source, &mut ctx);
            continue;
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if matches!(
                child.kind(),
                "using_directive" | "namespace_declaration" | "file_scoped_namespace_declaration"
                    | "declaration_list"
            ) {
                stack.push(child);
            }
        }
    }
    ctx
}

fn record_using_directive(node: Node<'_>, source: &str, ctx: &mut FileContext) {
    let Some(raw) = text(Some(node), source) else {
        return;
    };
    let trimmed = raw
        .trim_start_matches("global")
        .trim()
        .trim_start_matches("using")
        .trim()
        .trim_start_matches("static")
        .trim()
        .trim_end_matches(';')
        .trim();
    if let Some((alias, target)) = trimmed.split_once('=') {
        let target = target.trim().trim_start_matches("global::");
        if matches!(target, "Microsoft.AspNetCore.Mvc" | "Microsoft.AspNetCore.Mvc.Routing") {
            ctx.mvc_aliases.insert(alias.trim().to_string());
        }
        return;
    }
    let ns = trimmed.trim_start_matches("global::");
    if matches!(ns, "Microsoft.AspNetCore.Mvc" | "Microsoft.AspNetCore.Mvc.Routing") {
        ctx.imports_aspnet_mvc = true;
        ctx.global_mvc_import |= node.child(0).is_some_and(|child| child.kind() == "global");
    }
}

pub(super) fn has_aspnet_controller_identity(
    node: Node<'_>,
    source: &str,
    ctx: &FileContext,
) -> bool {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "attribute_list" {
            let mut ac = child.walk();
            for attr in child.named_children(&mut ac).filter(|n| n.kind() == "attribute") {
                if is_aspnet_attr(attr, source, ctx, CONTROLLER_ATTRS, true) {
                    return true;
                }
            }
        } else if child.kind() == "base_list" {
            let mut bc = child.walk();
            for base in child.named_children(&mut bc) {
                if is_short_type(Some(base), source, "ControllerBase")
                    || is_short_type(Some(base), source, "Controller")
                {
                    return true;
                }
            }
        }
    }
    false
}

pub(super) fn is_http_route_attribute(
    node: Node<'_>,
    source: &str,
    ctx: &FileContext,
    in_aspnet_controller: bool,
) -> bool {
    is_aspnet_attr(node, source, ctx, ROUTE_ATTRS, ctx.imports_aspnet_mvc || in_aspnet_controller)
}

fn is_aspnet_attr(
    node: Node<'_>,
    source: &str,
    ctx: &FileContext,
    allowed: &[&str],
    allow_unqualified: bool,
) -> bool {
    let Some(raw) = text(node.child_by_field_name("name"), source) else {
        return false;
    };
    let clean = raw.trim_start_matches("global::");
    let (qualifier, short_raw) = match clean.rsplit_once('.') {
        Some((q, s)) => (Some(q.trim()), s.trim()),
        None => (None, clean.trim()),
    };
    let short = short_raw.trim_start_matches('@');
    let base = short.strip_suffix("Attribute").unwrap_or(short);
    if !allowed.contains(&base) {
        return false;
    }
    match qualifier {
        Some(q) => q == "Microsoft.AspNetCore.Mvc" || ctx.mvc_aliases.contains(q),
        None => allow_unqualified,
    }
}

pub(super) fn is_router_type(node: Option<Node<'_>>, source: &str) -> bool {
    ROUTER_TYPES.iter().any(|expected| is_short_type(node, source, expected))
}

pub(super) fn is_builder_type(node: Option<Node<'_>>, source: &str) -> bool {
    is_short_type(node, source, "WebApplicationBuilder")
}

pub(super) fn is_router_expr(node: Node<'_>, source: &str, bindings: &Bindings) -> bool {
    match node.kind() {
        "identifier" => text(Some(node), source).is_some_and(|n| bindings.visible.routers.contains(n)),
        "member_access_expression" => is_this_member(node, source, &bindings.members.routers),
        "parenthesized_expression" => node.named_child(0).is_some_and(|c| is_router_expr(c, source, bindings)),
        "object_creation_expression" => is_router_type(node.child_by_field_name("type"), source),
        "invocation_expression" => is_router_call_expr(node, source, bindings),
        _ => false,
    }
}

fn is_router_call_expr(node: Node<'_>, source: &str, bindings: &Bindings) -> bool {
    let Some(func) = node.child_by_field_name("function").filter(|f| f.kind() == "member_access_expression") else {
        return false;
    };
    let (Some(member), Some(recv)) = (text(func.child_by_field_name("name"), source), func.child_by_field_name("expression")) else {
        return false;
    };
    match member {
        "Create" => is_short_type(Some(recv), source, "WebApplication"),
        "Build" => is_short_type(Some(recv), source, "WebApplication") || is_builder_expr(recv, source, bindings),
        // Convention extensions return their builder. Require evidence at the
        // root of the chain and stop at unrelated result-producing calls.
        "MapGroup" | "UseRouting" | "CacheOutput" | "AllowAnonymous" => is_router_expr(recv, source, bindings),
        m if ["With", "Require", "Disable", "AddEndpointFilter", "Produces", "Accepts", "ExcludeFromDescription"]
            .iter().any(|prefix| m.starts_with(prefix)) => is_router_expr(recv, source, bindings),
        _ => false,
    }
}

pub(super) fn is_builder_expr(node: Node<'_>, source: &str, bindings: &Bindings) -> bool {
    match node.kind() {
        "identifier" => text(Some(node), source).is_some_and(|n| bindings.visible.builders.contains(n)),
        "member_access_expression" => is_this_member(node, source, &bindings.members.builders),
        "parenthesized_expression" => node.named_child(0).is_some_and(|c| is_builder_expr(c, source, bindings)),
        "invocation_expression" => node
            .child_by_field_name("function")
            .filter(|f| f.kind() == "member_access_expression")
            .is_some_and(|func| {
                matches!(text(func.child_by_field_name("name"), source), Some("CreateBuilder" | "CreateSlimBuilder" | "CreateEmptyBuilder"))
                    && is_short_type(func.child_by_field_name("expression"), source, "WebApplication")
            }),
        _ => false,
    }
}

pub(super) fn is_this_member(node: Node<'_>, source: &str, set: &HashSet<String>) -> bool {
    text(node.child_by_field_name("expression"), source) == Some("this")
        && text(node.child_by_field_name("name"), source).is_some_and(|n| set.contains(n))
}

pub(super) fn is_short_type(node: Option<Node<'_>>, source: &str, expected: &str) -> bool {
    text(node, source).is_some_and(|raw| raw.trim_end_matches('?').rsplit(['.', ':']).next() == Some(expected))
}

pub(super) fn text<'a>(node: Option<Node<'_>>, source: &'a str) -> Option<&'a str> {
    source.get(node?.byte_range()).map(str::trim)
}
