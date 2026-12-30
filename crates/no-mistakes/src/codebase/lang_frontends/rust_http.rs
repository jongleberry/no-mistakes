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
#[path = "rust_http/imports.rs"]
mod imports;
#[path = "rust_http/link.rs"]
mod link;
#[path = "rust_http/resolve.rs"]
mod resolve;
#[path = "rust_http/routers.rs"]
mod routers;

pub(crate) use link::{link_cross_file, RustFileHttpSummary};

pub(super) fn extract_and_record(
    parsed: &syn::File,
    module: Option<&str>,
    path: &std::path::Path,
    summaries: &dashmap::DashMap<std::path::PathBuf, RustFileHttpSummary>,
) -> Vec<NativeRouteFact> {
    let (routes, summary) = extract_with_summary(parsed, module, true);
    if !summary.is_empty() {
        summaries.insert(path.to_path_buf(), summary);
    }
    routes
}

pub(super) fn extract_with_summary(
    parsed: &syn::File,
    module: Option<&str>,
    project: bool,
) -> (Vec<NativeRouteFact>, RustFileHttpSummary) {
    let attr_routes = attrs::collect_attr_routes(parsed);
    let mut summary = link::extract_summary(parsed, attr_routes.clone(), module);
    let (mut routes, mounted) = routers::extract_router_routes(parsed, &mut summary, project);
    for (handler, facts) in attr_routes {
        if !mounted.contains(&handler) {
            routes.extend(facts);
        }
    }
    routes.retain(|r| !r.method.starts_with("__ACTIX_"));
    routes.sort();
    routes.dedup();
    (routes, summary)
}

pub fn extract_from_file(parsed: &syn::File) -> Vec<NativeRouteFact> {
    extract_with_summary(parsed, None, false).0
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "rust_http_tests.rs"]
mod tests;
