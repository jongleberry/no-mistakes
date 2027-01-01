use super::eval::{eval_block, RouterValue};
use super::resolve::EvalCtx;
use crate::codebase::lang_frontends::http_evidence::NativeRouteFact;
use std::collections::{HashMap, HashSet};
use syn::{Item, ReturnType, Signature, Type};

pub(super) fn extract_router_routes(
    parsed: &syn::File,
    summary: &mut super::link::RustFileHttpSummary,
    project: bool,
) -> (Vec<NativeRouteFact>, HashSet<String>) {
    let gaps = std::cell::RefCell::default();
    let mut fn_map = HashMap::new();
    collect_items(&parsed.items, &mut Vec::new(), &mut fn_map);
    for (scope, _, _) in fn_map.values_mut() {
        scope.splice(..0, summary.module.iter().cloned());
    }
    let services = std::cell::RefCell::new(HashMap::new());
    let mut helper_names: Vec<String> = fn_map
        .iter()
        .filter(|(_, f)| returns_router_or_scope(&f.1.output))
        .map(|(name, _)| name.clone())
        .collect();
    helper_names.sort();

    let mut routes = Vec::new();
    let mut mounted = HashSet::new();
    let mut helper_routes: HashMap<String, Vec<NativeRouteFact>> = HashMap::new();
    let empty = HashMap::new();
    let base = EvalCtx {
        attrs: &summary.attr_routes,
        block: None,
        services: project.then_some(&services),
        module: &summary.module,
        gaps: &gaps,
        line: 0,
        helpers: &empty,
        use_aliases: &summary.scoped_use_aliases,
        mod_prefix: &[],
    };
    // Bounded fixed-point pass for helpers calling helpers (e.g. api_router -> v1_router).
    for _ in 0..4 {
        let mut changed = false;
        for name in &helper_names {
            let (mod_prefix, sig, body) = &fn_map[name];
            let mut env = seed_router_params(sig);
            let mut local_mounted = HashSet::new();
            let ctx = EvalCtx {
                helpers: &helper_routes,
                mod_prefix,
                ..base
            };
            let val = eval_block(body, true, ctx, &mut env, &mut local_mounted);
            let found = val.into_routes();
            if helper_routes.get(name) != Some(&found) {
                helper_routes.insert(name.clone(), found);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    let mut fn_names: Vec<String> = fn_map.keys().cloned().collect();
    fn_names.sort();
    for name in &fn_names {
        let (mod_prefix, sig, body) = &fn_map[name];
        let mut env = seed_router_params(sig);
        let ctx = EvalCtx {
            helpers: &helper_routes,
            mod_prefix,
            ..base
        };
        let val = eval_block(
            body,
            helper_names.contains(name),
            ctx,
            &mut env,
            &mut mounted,
        );
        if !helper_names.contains(name) {
            routes.extend(val.into_routes());
        }
    }
    for name in helper_names {
        if !mounted.contains(&format!("fn:{name}")) {
            routes.extend(helper_routes.remove(&name).unwrap_or_default());
        }
    }
    let services = services.into_inner();
    routes.retain(|route| {
        if route.method != "__SERVICE__" {
            return true;
        }
        if let Some(service) = services.get(&route.handler) {
            let mut mount = service.clone();
            mount.prefix = super::link::RouteMountPrefix::Literal(route.path.clone());
            summary.mounts.push(mount);
        }
        false
    });
    summary.gaps = gaps.into_inner();
    (routes, mounted)
}

fn collect_items<'a>(
    items: &'a [Item],
    mod_stack: &mut Vec<String>,
    map: &mut HashMap<String, (Vec<String>, &'a Signature, &'a syn::Block)>,
) {
    for item in items {
        match item {
            Item::Fn(func) => {
                let key = if mod_stack.is_empty() {
                    func.sig.ident.to_string()
                } else {
                    format!("{}::{}", mod_stack.join("::"), func.sig.ident)
                };
                map.insert(key, (mod_stack.clone(), &func.sig, &func.block));
            }
            Item::Impl(block) => {
                for item in &block.items {
                    if let syn::ImplItem::Fn(method) = item {
                        map.insert(
                            format!(
                                "impl:{}:{}",
                                method.sig.ident.span().start().line,
                                method.sig.ident
                            ),
                            (mod_stack.clone(), &method.sig, &method.block),
                        );
                    }
                }
            }
            Item::Mod(m) => {
                if let Some((_, inner)) = &m.content {
                    mod_stack.push(m.ident.to_string());
                    collect_items(inner, mod_stack, map);
                    mod_stack.pop();
                }
            }
            _ => {}
        }
    }
}

fn returns_router_or_scope(ret: &ReturnType) -> bool {
    let ReturnType::Type(_, ty) = ret else {
        return false;
    };
    is_router_type(ty)
}

fn seed_router_params(func: &Signature) -> HashMap<String, RouterValue> {
    let mut env = HashMap::new();
    for input in &func.inputs {
        if let syn::FnArg::Typed(pat_ty) = input {
            if let syn::Pat::Ident(ident) = pat_ty.pat.as_ref() {
                if is_router_type(&pat_ty.ty) {
                    env.insert(ident.ident.to_string(), RouterValue::Routes(Vec::new()));
                } else {
                    env.insert(ident.ident.to_string(), RouterValue::NotRouter);
                }
            }
        }
    }
    env
}

pub(super) fn is_router_type(ty: &Type) -> bool {
    match ty {
        Type::Reference(r) => is_router_type(&r.elem),
        Type::Path(p) => p.path.segments.last().is_some_and(|seg| {
            matches!(
                seg.ident.to_string().as_str(),
                "Router" | "Scope" | "Rocket" | "App" | "ServiceConfig"
            )
        }),
        _ => false,
    }
}
