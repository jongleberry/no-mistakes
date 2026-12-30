use super::eval::{eval_expr, lit_str, RouterValue};
use super::eval_mount::{apply_mount, apply_service};
use crate::codebase::lang_frontends::http_evidence::{
    join_route_prefix, normalize_http_method, normalize_route_path, NativeRouteFact,
};
use std::collections::{HashMap, HashSet};
use syn::{Expr, ExprMethodCall};

#[expect(
    clippy::too_many_arguments,
    reason = "Dispatches router method evaluation over shared immutable context"
)]
pub(super) fn apply_method(
    method_name: &str,
    line: usize,
    mc: &ExprMethodCall,
    base: &mut RouterValue,
    attrs: &HashMap<String, Vec<NativeRouteFact>>,
    helpers: &HashMap<String, Vec<NativeRouteFact>>,
    env: &HashMap<String, RouterValue>,
    mounted: &mut HashSet<String>,
    mod_prefix: &[String],
) {
    let RouterValue::Routes(routes) = base else {
        return;
    };
    let active_resource = routes
        .iter()
        .find(|r| r.method == "__ACTIX_RES__")
        .map(|r| r.path.clone());
    let active_scope = routes
        .iter()
        .find(|r| r.method == "__ACTIX_SCOPE__")
        .map(|r| r.path.clone());
    match method_name {
        "route" => apply_route(line, mc, routes, active_resource, active_scope),
        "nest" => apply_nest(mc, routes, attrs, helpers, env, mounted, mod_prefix),
        "merge" => apply_merge(mc, routes, attrs, helpers, env, mounted, mod_prefix),
        "service" => apply_service(
            mc,
            routes,
            active_scope.as_deref(),
            attrs,
            helpers,
            env,
            mounted,
            mod_prefix,
        ),
        "mount" => apply_mount(mc, routes, attrs, mounted, mod_prefix),
        _ => {}
    }
}

fn apply_route(
    line: usize,
    mc: &ExprMethodCall,
    routes: &mut Vec<NativeRouteFact>,
    active_resource: Option<String>,
    active_scope: Option<String>,
) {
    if let Some(res_path) = active_resource {
        if let Some((verb, handler)) = mc.args.first().and_then(actix_route_arg) {
            routes.push(NativeRouteFact {
                method: verb,
                path: normalize_route_path(&res_path),
                handler,
                line,
                implicit_head: false,
            });
        }
        return;
    }
    let (Some(path), Some(arg)) = (mc.args.first().and_then(lit_str), mc.args.get(1)) else {
        return;
    };
    if !(path.starts_with('/') || path.is_empty() && active_scope.is_some()) {
        return;
    }
    let parsed = if active_scope.is_some() {
        actix_route_arg(arg)
            .map(|(v, h)| (v, h, false))
            .or_else(|| axum_method_router_arg(arg).map(|(v, h)| (v, h, true)))
    } else {
        axum_method_router_arg(arg).map(|(v, h)| (v, h, true))
    };
    if let Some((verb, handler, is_axum)) = parsed {
        let full = match active_scope {
            Some(scope) => join_route_prefix(&scope, &path),
            None => normalize_route_path(&path),
        };
        let implicit_head = is_axum && verb == "GET";
        routes.push(NativeRouteFact {
            method: verb,
            path: full,
            handler,
            line,
            implicit_head,
        });
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "Passes shared router evaluation context"
)]
fn apply_nest(
    mc: &ExprMethodCall,
    routes: &mut Vec<NativeRouteFact>,
    attrs: &HashMap<String, Vec<NativeRouteFact>>,
    helpers: &HashMap<String, Vec<NativeRouteFact>>,
    env: &HashMap<String, RouterValue>,
    mounted: &mut HashSet<String>,
    mod_prefix: &[String],
) {
    let (Some(prefix), Some(sub_expr)) = (mc.args.first().and_then(lit_str), mc.args.get(1)) else {
        return;
    };
    if !prefix.starts_with('/') {
        return;
    }
    let sub = eval_expr(sub_expr, attrs, helpers, env, mounted, mod_prefix);
    for mut r in sub.into_routes() {
        if !r.method.starts_with("__ACTIX_") {
            r.path = join_route_prefix(&prefix, &r.path);
            routes.push(r);
        }
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "Passes shared router evaluation context"
)]
fn apply_merge(
    mc: &ExprMethodCall,
    routes: &mut Vec<NativeRouteFact>,
    attrs: &HashMap<String, Vec<NativeRouteFact>>,
    helpers: &HashMap<String, Vec<NativeRouteFact>>,
    env: &HashMap<String, RouterValue>,
    mounted: &mut HashSet<String>,
    mod_prefix: &[String],
) {
    if let Some(sub_expr) = mc.args.first() {
        let sub = eval_expr(sub_expr, attrs, helpers, env, mounted, mod_prefix);
        routes.extend(
            sub.into_routes()
                .into_iter()
                .filter(|r| !r.method.starts_with("__ACTIX_")),
        );
    }
}

fn axum_method_router_arg(expr: &Expr) -> Option<(String, String)> {
    // Deliberately rejects chained `.route("/x", get(a).post(b))` (Expr::MethodCall).
    let Expr::Call(call) = expr else {
        return None;
    };
    let verb = path_last_ident(&call.func)?;
    if !matches!(
        verb.as_str(),
        "get" | "post" | "put" | "patch" | "delete" | "head" | "options" | "trace" | "any"
    ) {
        return None;
    }
    let handler = call.args.first().and_then(path_last_ident)?;
    Some((normalize_http_method(&verb), handler))
}

fn actix_route_arg(expr: &Expr) -> Option<(String, String)> {
    let Expr::MethodCall(to_call) = expr else {
        return None;
    };
    if to_call.method != "to" {
        return None;
    }
    let handler = to_call.args.first().and_then(path_last_ident)?;
    let Expr::Call(verb_call) = to_call.receiver.as_ref() else {
        return None;
    };
    let verb = path_last_ident(&verb_call.func)?;
    if !matches!(
        verb.as_str(),
        "get" | "post" | "put" | "patch" | "delete" | "options" | "head"
    ) {
        return None;
    }
    Some((normalize_http_method(&verb), handler))
}

fn path_last_ident(expr: &Expr) -> Option<String> {
    let Expr::Path(p) = expr else {
        return None;
    };
    p.path.segments.last().map(|s| s.ident.to_string())
}
