pub(super) use super::eval_helpers::{discarded_builder, lit_str, pat_ident, route_macro_handlers};
use crate::codebase::lang_frontends::http_evidence::NativeRouteFact;
use std::collections::{HashMap, HashSet};
use syn::{Block, Expr, ExprCall, ExprMethodCall, Stmt};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum RouterValue {
    Routes(Vec<NativeRouteFact>),
    NotRouter,
}

pub(super) fn eval_block(
    block: &Block,
    returns_router: bool,
    attrs: &HashMap<String, Vec<NativeRouteFact>>,
    helpers: &HashMap<String, Vec<NativeRouteFact>>,
    env: &mut HashMap<String, RouterValue>,
    mounted: &mut HashSet<String>,
    mod_prefix: &[String],
) -> RouterValue {
    let mut accumulated = Vec::new();
    for stmt in &block.stmts {
        match stmt {
            Stmt::Local(local) => {
                if let Some(init) = &local.init {
                    let val = eval_expr(&init.expr, attrs, helpers, env, mounted, mod_prefix);
                    if let Some(name) = pat_ident(&local.pat) {
                        env.insert(name, val);
                    }
                }
            }
            Stmt::Expr(expr, semi) => {
                if returns_router && semi.is_some() && discarded_builder(expr, helpers) {
                    continue;
                }
                if let RouterValue::Routes(r) =
                    eval_expr(expr, attrs, helpers, env, mounted, mod_prefix)
                {
                    accumulated.extend(r);
                }
            }
            Stmt::Macro(_) | Stmt::Item(_) => {}
        }
    }
    RouterValue::Routes(accumulated)
}

pub(super) fn eval_expr(
    expr: &Expr,
    attrs: &HashMap<String, Vec<NativeRouteFact>>,
    helpers: &HashMap<String, Vec<NativeRouteFact>>,
    env: &HashMap<String, RouterValue>,
    mounted: &mut HashSet<String>,
    mod_prefix: &[String],
) -> RouterValue {
    match expr {
        Expr::Await(a) => eval_expr(&a.base, attrs, helpers, env, mounted, mod_prefix),
        Expr::Try(t) => eval_expr(&t.expr, attrs, helpers, env, mounted, mod_prefix),
        Expr::Return(r) => r.expr.as_ref().map_or(RouterValue::NotRouter, |e| {
            eval_expr(e, attrs, helpers, env, mounted, mod_prefix)
        }),
        Expr::Paren(p) => eval_expr(&p.expr, attrs, helpers, env, mounted, mod_prefix),
        Expr::Block(b) => {
            let mut sub_env = env.clone();
            eval_block(
                &b.block,
                true,
                attrs,
                helpers,
                &mut sub_env,
                mounted,
                mod_prefix,
            )
        }
        Expr::Path(p) => {
            if let Some(ident) = p.path.get_ident() {
                let name = ident.to_string();
                if let Some(val) = env.get(&name) {
                    return val.clone();
                }
                if name == "router" || name == "app" {
                    return RouterValue::Routes(Vec::new());
                }
            }
            RouterValue::NotRouter
        }
        Expr::Call(call) => eval_call(call, attrs, helpers, env, mounted, mod_prefix),
        Expr::MethodCall(mc) => eval_method_call(mc, attrs, helpers, env, mounted, mod_prefix),
        _ => RouterValue::NotRouter,
    }
}

fn eval_call(
    call: &ExprCall,
    attrs: &HashMap<String, Vec<NativeRouteFact>>,
    helpers: &HashMap<String, Vec<NativeRouteFact>>,
    env: &HashMap<String, RouterValue>,
    mounted: &mut HashSet<String>,
    mod_prefix: &[String],
) -> RouterValue {
    let Expr::Path(p) = call.func.as_ref() else {
        return RouterValue::NotRouter;
    };
    let segs: Vec<_> = p
        .path
        .segments
        .iter()
        .map(|s| s.ident.to_string())
        .collect();
    let refs: Vec<&str> = segs.iter().map(String::as_str).collect();
    match refs.as_slice() {
        ["HttpServer", "new"] | ["actix_web", "HttpServer", "new"] => match call.args.first() {
            Some(Expr::Closure(factory)) => {
                eval_expr(&factory.body, attrs, helpers, env, mounted, mod_prefix)
            }
            _ => RouterValue::NotRouter,
        },
        ["Router", "new"]
        | ["axum", "Router", "new"]
        | ["App", "new"]
        | ["actix_web", "App", "new"]
        | ["rocket", "build"] => RouterValue::Routes(Vec::new()),
        ["web", "resource"] | ["actix_web", "web", "resource"] => {
            let Some(path) = call.args.first().and_then(lit_str) else {
                return RouterValue::NotRouter;
            };
            if !path.starts_with('/') {
                return RouterValue::NotRouter;
            }
            RouterValue::Routes(vec![NativeRouteFact {
                method: "__ACTIX_RES__".to_string(),
                path,
                line: call.paren_token.span.open().start().line,
                ..Default::default()
            }])
        }
        ["web", "scope"] | ["actix_web", "web", "scope"] => {
            let Some(prefix) = call.args.first().and_then(lit_str) else {
                return RouterValue::NotRouter;
            };
            if !prefix.starts_with('/') {
                return RouterValue::NotRouter;
            }
            RouterValue::Routes(vec![NativeRouteFact {
                method: "__ACTIX_SCOPE__".to_string(),
                path: prefix,
                line: call.paren_token.span.open().start().line,
                ..Default::default()
            }])
        }
        _ => {
            if let Some(last) = refs.last() {
                if let Some(found) = helpers.get(*last) {
                    mounted.insert(format!("fn:{last}"));
                    return RouterValue::Routes(found.clone());
                }
            }
            let routes: Vec<_> = call
                .args
                .iter()
                .flat_map(|arg| {
                    eval_expr(arg, attrs, helpers, env, mounted, mod_prefix).into_routes()
                })
                .collect();
            if routes.is_empty() {
                RouterValue::NotRouter
            } else {
                RouterValue::Routes(routes)
            }
        }
    }
}

fn eval_method_call(
    mc: &ExprMethodCall,
    attrs: &HashMap<String, Vec<NativeRouteFact>>,
    helpers: &HashMap<String, Vec<NativeRouteFact>>,
    env: &HashMap<String, RouterValue>,
    mounted: &mut HashSet<String>,
    mod_prefix: &[String],
) -> RouterValue {
    let mut base = eval_expr(&mc.receiver, attrs, helpers, env, mounted, mod_prefix);
    super::eval_methods::apply_method(
        &mc.method.to_string(),
        mc.method.span().start().line,
        mc,
        &mut base,
        attrs,
        helpers,
        env,
        mounted,
        mod_prefix,
    );
    base
}
