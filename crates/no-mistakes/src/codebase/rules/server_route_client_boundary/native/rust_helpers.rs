use std::collections::HashSet;
use syn::{Attribute, Expr, ExprCall, Type, UseTree};

pub(super) fn path_strings(path: &syn::Path) -> Vec<String> {
    path.segments.iter().map(|s| s.ident.to_string()).collect()
}

pub(super) fn scan_use_tree(
    tree: &UseTree,
    prefix: &mut Vec<String>,
    imports_reqwest_client: &mut bool,
    imports_server_router: &mut bool,
    client_evidence: &mut bool,
) {
    match tree {
        UseTree::Path(path) => {
            prefix.push(path.ident.to_string());
            scan_use_tree(&path.tree, prefix, imports_reqwest_client, imports_server_router, client_evidence);
            prefix.pop();
        }
        UseTree::Group(group) => {
            for item in &group.items {
                scan_use_tree(item, prefix, imports_reqwest_client, imports_server_router, client_evidence);
            }
        }
        UseTree::Name(name) => {
            mark_use_root(prefix, Some(&name.ident.to_string()), imports_reqwest_client, imports_server_router);
        }
        UseTree::Glob(_) => {
            mark_use_root(prefix, None, imports_reqwest_client, imports_server_router);
        }
        UseTree::Rename(rename) => {
            if prefix.first().is_some_and(|root| root == "reqwest") && rename.ident == "Client" {
                *client_evidence = true;
            }
            let leaf = if rename.ident == rename.rename {
                rename.ident.to_string()
            } else {
                String::new()
            };
            mark_use_root(prefix, Some(&leaf), imports_reqwest_client, imports_server_router);
        }
    }
}

fn mark_use_root(
    prefix: &[String],
    leaf: Option<&str>,
    imports_reqwest_client: &mut bool,
    imports_server_router: &mut bool,
) {
    match prefix.first().map(String::as_str) {
        Some("reqwest") if leaf.is_none_or(|name| name == "Client") => {
            *imports_reqwest_client = true;
        }
        Some("axum" | "actix_web" | "rocket") => {
            *imports_server_router = true;
        }
        _ => {}
    }
}

pub(super) fn is_client_type(ty: &Type, imports_reqwest: bool) -> bool {
    match ty {
        Type::Reference(r) => is_client_type(&r.elem, imports_reqwest),
        Type::Path(p) => {
            let segs = path_strings(&p.path);
            let refs: Vec<&str> = segs.iter().map(String::as_str).collect();
            matches!(refs.as_slice(), ["reqwest", "Client"] | ["reqwest", "blocking", "Client"])
                || (imports_reqwest && refs.as_slice() == ["Client"])
        }
        _ => false,
    }
}

pub(super) fn is_router_type(ty: &Type, imports_server_router: bool) -> bool {
    match ty {
        Type::Reference(r) => is_router_type(&r.elem, imports_server_router),
        Type::Path(p) => {
            let segs = path_strings(&p.path);
            let refs: Vec<&str> = segs.iter().map(String::as_str).collect();
            matches!(
                refs.as_slice(),
                ["axum", "Router"]
                    | ["actix_web", "App"]
                    | ["actix_web", "Scope"]
                    | ["actix_web", "web", "ServiceConfig"]
                    | ["actix_web", "web", "Scope"]
                    | ["rocket", "Rocket"]
            ) || (imports_server_router
                && matches!(
                    refs.as_slice(),
                    ["Router"]
                        | ["App"]
                        | ["Scope"]
                        | ["ServiceConfig"]
                        | ["web", "ServiceConfig"]
                        | ["web", "Scope"]
                        | ["Rocket"]
                ))
        }
        _ => false,
    }
}

pub(super) fn is_client_expr(expr: &Expr, clients: &HashSet<String>, imports_reqwest: bool) -> bool {
    match expr {
        Expr::Path(p) => p.path.get_ident().is_some_and(|id| clients.contains(&id.to_string())),
        Expr::Reference(r) => is_client_expr(&r.expr, clients, imports_reqwest),
        Expr::Paren(p) => is_client_expr(&p.expr, clients, imports_reqwest),
        Expr::Call(call) => {
            is_reqwest_ctor(call, "new", imports_reqwest)
                || is_reqwest_ctor(call, "default", imports_reqwest)
        }
        Expr::MethodCall(mc) => {
            matches!(mc.method.to_string().as_str(), "build" | "unwrap" | "expect")
                && (is_reqwest_builder(&mc.receiver, imports_reqwest)
                    || is_client_expr(&mc.receiver, clients, imports_reqwest))
        }
        _ => false,
    }
}

fn is_reqwest_ctor(call: &ExprCall, method: &str, imports_reqwest: bool) -> bool {
    let Expr::Path(p) = call.func.as_ref() else {
        return false;
    };
    let segs = path_strings(&p.path);
    let refs: Vec<&str> = segs.iter().map(String::as_str).collect();
    matches!(
        refs.as_slice(),
        ["reqwest", "Client", m] | ["reqwest", "blocking", "Client", m] if *m == method
    ) || (imports_reqwest && refs.as_slice() == ["Client", method])
}

fn is_reqwest_builder(expr: &Expr, imports_reqwest: bool) -> bool {
    match expr {
        Expr::Call(call) => is_reqwest_ctor(call, "builder", imports_reqwest),
        Expr::MethodCall(mc) => is_reqwest_builder(&mc.receiver, imports_reqwest),
        _ => false,
    }
}

pub(super) fn is_router_expr(expr: &Expr, routers: &HashSet<String>, imports_router: bool) -> bool {
    match expr {
        Expr::Path(p) => p.path.get_ident().is_some_and(|id| routers.contains(&id.to_string())),
        Expr::Reference(r) => is_router_expr(&r.expr, routers, imports_router),
        Expr::Paren(p) => is_router_expr(&p.expr, routers, imports_router),
        Expr::Call(call) => is_router_ctor(call, imports_router),
        Expr::MethodCall(mc) => is_router_expr(&mc.receiver, routers, imports_router),
        _ => false,
    }
}

fn is_router_ctor(call: &ExprCall, imports_server_router: bool) -> bool {
    let Expr::Path(p) = call.func.as_ref() else {
        return false;
    };
    let segs = path_strings(&p.path);
    let refs: Vec<&str> = segs.iter().map(String::as_str).collect();
    matches!(
        refs.as_slice(),
        ["axum", "Router", "new"]
            | ["actix_web", "App", "new"]
            | ["actix_web", "web", "scope"]
            | ["rocket", "build"]
    ) || (imports_server_router
        && matches!(refs.as_slice(), ["Router", "new"] | ["App", "new"] | ["web", "scope"]))
}

pub(super) fn is_server_route_attr(attr: &Attribute, imports_server_router: bool) -> bool {
    let segs = path_strings(attr.path());
    let refs: Vec<&str> = segs.iter().map(String::as_str).collect();
    let is_verb = |verb: &str| {
        matches!(verb, "get" | "post" | "put" | "patch" | "delete" | "head" | "options")
    };
    let matched = match refs.as_slice() {
        ["actix_web", verb] | ["rocket", verb] => is_verb(verb),
        [verb] if imports_server_router => is_verb(verb),
        _ => false,
    };
    matched && attr.meta.require_list().is_ok()
}
