use crate::codebase::lang_frontends::http_evidence::NativeRouteFact;

#[path = "rust_http/attrs.rs"]
mod attrs;
#[path = "rust_http/eval.rs"]
mod eval;
#[path = "rust_http/eval_helpers.rs"]
mod eval_helpers;
#[path = "rust_http/eval_methods.rs"]
mod eval_methods;
#[path = "rust_http/eval_mount.rs"]
mod eval_mount;
#[path = "rust_http/routers.rs"]
mod routers;

pub(super) fn extract_from_file(parsed: &syn::File) -> Vec<NativeRouteFact> {
    let attr_routes = attrs::collect_attr_routes(parsed);
    let (mut routes, mounted) = routers::extract_router_routes(parsed, &attr_routes);
    for (handler, facts) in attr_routes {
        if !mounted.contains(&handler) {
            routes.extend(facts);
        }
    }
    routes.retain(|r| !r.method.starts_with("__ACTIX_"));
    routes.sort();
    routes.dedup();
    routes
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "rust_http_tests.rs"]
mod tests;
