use super::eval::{eval_block, RouterValue};
use crate::codebase::lang_frontends::http_evidence::NativeRouteFact;
use std::collections::{HashMap, HashSet};
use syn::{Item, ReturnType, Signature, Type};

pub(super) fn extract_router_routes(
    parsed: &syn::File,
    attr_routes: &HashMap<String, Vec<NativeRouteFact>>,
) -> (Vec<NativeRouteFact>, HashSet<String>) {
    let mut fn_map = HashMap::new();
    collect_items(&parsed.items, &mut fn_map);
    let mut helper_names: Vec<String> = fn_map
        .iter()
        .filter(|(_, f)| returns_router_or_scope(&f.0.output))
        .map(|(name, _)| name.clone())
        .collect();
    helper_names.sort();

    let mut routes = Vec::new();
    let mut mounted = HashSet::new();
    let mut helper_routes: HashMap<String, Vec<NativeRouteFact>> = HashMap::new();
    // Bounded fixed-point pass for helpers calling helpers (e.g. api_router -> v1_router).
    for _ in 0..4 {
        let mut changed = false;
        for name in &helper_names {
            let func = fn_map[name];
            let mut env = seed_router_params(func.0);
            let mut local_mounted = HashSet::new();
            let val = eval_block(
                func.1,
                true,
                attr_routes,
                &helper_routes,
                &mut env,
                &mut local_mounted,
            );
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
        let func = fn_map[name];
        let mut env = seed_router_params(func.0);
        let val = eval_block(
            func.1,
            helper_names.contains(name),
            attr_routes,
            &helper_routes,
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
    (routes, mounted)
}

fn collect_items<'a>(
    items: &'a [Item],
    map: &mut HashMap<String, (&'a Signature, &'a syn::Block)>,
) {
    for item in items {
        match item {
            Item::Fn(func) => {
                map.insert(func.sig.ident.to_string(), (&func.sig, &func.block));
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
                            (&method.sig, &method.block),
                        );
                    }
                }
            }
            Item::Mod(m) => {
                if let Some((_, inner)) = &m.content {
                    collect_items(inner, map);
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
