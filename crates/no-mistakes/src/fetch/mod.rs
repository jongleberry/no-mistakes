pub use no_mistakes_ts_analysis::fetch::{
    cache, cache_opts, helpers, import_shape, types, url_extract, visit_helpers, visitor,
    visitor_state,
};
pub mod imports {
    pub use no_mistakes_ts_analysis::fetch::imports::*;

    #[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
    mod tests;
}
pub mod resolve {
    pub use no_mistakes_ts_analysis::fetch::resolve::*;

    #[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
    mod tests;
}
mod bindings;
pub mod file_analysis;
pub(crate) mod file_facts;
pub mod import_routes;
mod paths;
pub mod route_analysis;

#[doc(hidden)]
pub use file_facts::ParsedFileCache;
#[doc(hidden)]
pub use import_routes::{
    route_reaches_target_from_visible_with_facts_and_session, RouteTargetFacts,
};
#[doc(hidden)]
pub use route_analysis::{
    collect_route_fetches_from_visible_with_facts,
    collect_route_fetches_from_visible_with_facts_and_session, PreparedImports,
};

pub fn configured_http_client_helpers(
    helpers: &[crate::config::v2::schema::HttpClientHelper],
) -> Vec<helpers::HttpClientHelper> {
    helpers
        .iter()
        .map(|helper| helpers::HttpClientHelper {
            module: helper.module.clone(),
            export: helper.export.clone(),
            method: helper.method.clone(),
            url_argument: helper.url_argument,
            function: helper.function.unwrap_or_default(),
            method_argument: helper.method_argument,
        })
        .collect()
}
