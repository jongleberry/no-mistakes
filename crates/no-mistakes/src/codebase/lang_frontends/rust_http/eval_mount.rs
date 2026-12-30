use super::eval::{eval_expr, lit_str, RouterValue};
use super::resolve::{path_segments, route_macro_segments, EvalCtx};
use crate::codebase::lang_frontends::http_evidence::{join_route_prefix, NativeRouteFact};
use std::collections::{HashMap, HashSet};
use syn::{Expr, ExprMethodCall};

pub(super) fn apply_service(
    mc: &ExprMethodCall,
    routes: &mut Vec<NativeRouteFact>,
    scope: Option<&str>,
    ctx: EvalCtx<'_>,
    env: &mut HashMap<String, RouterValue>,
    mounted: &mut HashSet<String>,
) {
    let Some(arg) = mc.args.first() else {
        return;
    };
    if let Expr::Path(p) = arg {
        let segs = path_segments(&p.path);
        if let Some(services) = ctx.services {
            // Carry nested scopes through the builder until all package imports are known.
            let pos = mc.method.span().start();
            let id = format!("{}:{}", pos.line, pos.column);
            services
                .borrow_mut()
                .entry(id.clone())
                .or_insert_with(|| super::link::RouteMount {
                    line: pos.line,
                    inline_mod: ctx.mod_prefix.to_vec(),
                    block: ctx.block.cloned(),
                    prefix: super::link::RouteMountPrefix::Literal(String::new()),
                    targets: super::link::RouteMountTargets::Service(segs),
                });
            routes.push(NativeRouteFact {
                method: "__SERVICE__".into(),
                handler: id,
                path: scope.unwrap_or_default().into(),
                line: pos.line,
                ..Default::default()
            });
        } else if let Some(key) = ctx.resolve_attr(&segs) {
            mounted.insert(key.clone());
            push_scoped(routes, ctx.attrs[&key].clone(), scope);
        }
    } else {
        let sub = eval_expr(arg, ctx, env, mounted);
        let filtered = sub
            .into_routes()
            .into_iter()
            .filter(|r| !r.method.starts_with("__ACTIX_"));
        push_scoped(routes, filtered, scope);
    }
}

pub(super) fn apply_mount(
    mc: &ExprMethodCall,
    routes: &mut Vec<NativeRouteFact>,
    ctx: EvalCtx<'_>,
    mounted: &mut HashSet<String>,
) {
    // Project mounts are linked once against the complete package, including globs.
    if ctx.services.is_some() {
        return;
    }
    let (Some(prefix), Some(Expr::Macro(mac))) =
        (mc.args.first().and_then(lit_str), mc.args.get(1))
    else {
        return;
    };
    if !prefix.starts_with('/') {
        return;
    }
    if let Some(handlers) = route_macro_segments(mac) {
        for segs in handlers {
            if let Some(key) = ctx.resolve_attr(&segs) {
                mounted.insert(key.clone());
                push_scoped(routes, ctx.attrs[&key].clone(), Some(&prefix));
            }
        }
    }
}

fn push_scoped(
    routes: &mut Vec<NativeRouteFact>,
    items: impl IntoIterator<Item = NativeRouteFact>,
    scope: Option<&str>,
) {
    for mut r in items {
        if let Some(s) = scope {
            r.path = join_route_prefix(s, &r.path);
        }
        routes.push(r);
    }
}
