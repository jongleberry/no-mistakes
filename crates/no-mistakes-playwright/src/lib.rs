//! Playwright and Next.js static analyzers and rule evaluators for `no-mistakes`.

pub mod analysis;
pub mod ast;
pub mod cli;
pub mod facts;
pub mod matcher;
pub mod navigation;
#[cfg(test)]
#[path = "tests/navigation_tests.rs"]
mod navigation_tests;
pub mod next_metadata;
mod next_metadata_classification;
pub mod next_metadata_exports;
#[cfg(test)]
mod next_metadata_exports_tests;
#[cfg(test)]
mod next_metadata_tests;
pub mod nextjs_no_api_routes;
pub mod nextjs_no_caching;
pub mod nextjs_redirect_destinations;
pub mod playwright_config;
mod property_writes;
pub mod test_calls;
#[doc(hidden)]
pub use test_calls as playwright_tests;
#[cfg(test)]
#[path = "tests/edges_tests.rs"]
mod edges_tests;
#[cfg(test)]
#[path = "tests/helper_reference_tests.rs"]
mod helper_reference_tests;
pub mod integration_routes;
pub mod playwright_urls;
pub mod routes;
pub mod rule_findings;
pub mod schema;
pub mod selectors;
pub mod sveltekit;
pub mod test_flow;
#[cfg(test)]
pub(crate) mod test_support;
pub mod unresolved;
pub mod url;
#[cfg(test)]
#[path = "tests/url_tests.rs"]
mod url_tests;
