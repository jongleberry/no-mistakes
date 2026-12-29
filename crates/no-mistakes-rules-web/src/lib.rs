//! Web-frontend (Next.js, Vite) rule implementations above `no-mistakes-core`.

pub mod nextjs_no_api_routes;
pub mod nextjs_no_caching;
pub mod nextjs_no_interrupt_below_loading;
pub mod nextjs_redirect_destinations;
pub mod vite_optimize_deps_nested_imports;

use no_mistakes_core::codebase::rules::rule_set::WebRules;

/// Registered web-frontend rule table wired by the `no-mistakes` facade.
pub static RULES: WebRules = WebRules {
    vite_validate_options: vite_optimize_deps_nested_imports::validate_options,
    vite_check_prepared:
        vite_optimize_deps_nested_imports::check_with_files_sources_and_deferred_suppression,
    nextjs_interrupt_validate_options: nextjs_no_interrupt_below_loading::validate_options,
    nextjs_interrupt_check: nextjs_no_interrupt_below_loading::check,
    nextjs_api_routes_check_files: nextjs_no_api_routes::check_files,
    nextjs_api_routes_check_aggregate: nextjs_no_api_routes::check_with_facts_for_aggregate,
    nextjs_caching_check_files: nextjs_no_caching::check_files,
    nextjs_caching_diagnostics_aggregate: nextjs_no_caching::diagnostics_with_facts_for_aggregate,
    nextjs_redirect_validate_options: nextjs_redirect_destinations::validate_options,
    nextjs_redirect_advisories_prepared: nextjs_redirect_destinations::advisories_prepared,
    nextjs_redirect_diagnostics_prepared: nextjs_redirect_destinations::diagnostics_prepared,
    nextjs_redirect_finish_findings: nextjs_redirect_destinations::finish_findings,
};

#[cfg(test)]
pub(crate) mod test_support;
