use super::eval::{eval_expr, lit_str, route_macro_handlers, RouterValue};
use crate::codebase::lang_frontends::http_evidence::{join_route_prefix, NativeRouteFact};
use std::collections::{HashMap, HashSet};
use syn::{Expr, ExprMethodCall};

#[expect(
    clippy::too_many_arguments,
    reason = "Passes shared router evaluation context"
)]
pub(super) fn apply_service(
    mc: &ExprMethodCall,
    routes: &mut Vec<NativeRouteFact>,
    scope: Option<&str>,
    attrs: &HashMap<String, Vec<NativeRouteFact>>,
    helpers: &HashMap<String, Vec<NativeRouteFact>>,
    env: &HashMap<String, RouterValue>,
    mounted: &mut HashSet<String>,
    mod_prefix: &[String],
) {
    let Some(arg) = mc.args.first() else {
        return;
    };
    if let Expr::Path(p) = arg {
        if let Some(ident) = p.path.get_ident() {
            let name = ident.to_string();
            if let Some(facts) = attrs.get(&name) {
                mounted.insert(name);
                push_scoped(routes, facts.clone(), scope);
            }
        }
    } else {
        let sub = eval_expr(arg, attrs, helpers, env, mounted, mod_prefix);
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
    attrs: &HashMap<String, Vec<NativeRouteFact>>,
    mounted: &mut HashSet<String>,
    mod_prefix: &[String],
) {
    let (Some(prefix), Some(Expr::Macro(mac))) =
        (mc.args.first().and_then(lit_str), mc.args.get(1))
    else {
        return;
    };
    if !prefix.starts_with('/') {
        return;
    }
    if let Some(handlers) = route_macro_handlers(mac) {
        for name in handlers {
            let key = if mod_prefix.is_empty() {
                name
            } else {
                format!("{}::{name}", mod_prefix.join("::"))
            };
            if let Some(facts) = attrs.get(&key) {
                mounted.insert(key);
                push_scoped(routes, facts.clone(), Some(&prefix));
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
