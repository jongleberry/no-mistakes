//! Web-frontend (React, Next.js, Vite, Storybook) rule implementations above `no-mistakes-core`.

pub mod nested_controls;
pub mod nextjs_no_api_routes;
pub mod nextjs_no_caching;
pub mod nextjs_no_interrupt_below_loading;
pub mod nextjs_redirect_destinations;
pub mod require_storybook_stories;
pub mod vite_optimize_deps_nested_imports;

use no_mistakes_core::codebase::rules::rule_set::WebRules;

/// Registered web-frontend rule table wired by the `no-mistakes` facade.
pub static RULES: WebRules = WebRules {
    nested_controls_collect_program: nested_controls::collect_program_opaque,
    nested_controls_diagnostics_with_graph: nested_controls::diagnostics_with_graph,
    storybook_validate_options: require_storybook_stories::validate_options,
    storybook_configured_story_files: require_storybook_stories::configured_story_files,
    storybook_authorize_configured_sources: require_storybook_stories::authorize_configured_sources,
    storybook_check_prepared: require_storybook_stories::check_with_prepared_facts_for_aggregate,
    storybook_check_standalone: require_storybook_stories::check,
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
pub(crate) fn ensure_installed() {
    no_mistakes_core::codebase::rules::rule_set::install_web_for_tests(&RULES);
}

#[cfg(test)]
pub(crate) fn check_fact_map(
    files: Vec<std::path::PathBuf>,
    entries: impl IntoIterator<
        Item = (
            std::path::PathBuf,
            std::sync::Arc<no_mistakes_core::codebase::check_facts::CheckFileFacts>,
        ),
    >,
) -> no_mistakes_core::codebase::check_facts::CheckFactMap {
    let mut map = no_mistakes_core::codebase::check_facts::CheckFactMap::default();
    map.files = files;
    for (path, facts) in entries {
        map.ts.insert(path, facts);
    }
    map
}

#[cfg(test)]
pub(crate) fn file_facts(
    build: impl FnOnce(&mut no_mistakes_core::codebase::check_facts::CheckFileFacts),
) -> std::sync::Arc<no_mistakes_core::codebase::check_facts::CheckFileFacts> {
    let mut facts = no_mistakes_core::codebase::check_facts::CheckFileFacts::default();
    build(&mut facts);
    std::sync::Arc::new(facts)
}
