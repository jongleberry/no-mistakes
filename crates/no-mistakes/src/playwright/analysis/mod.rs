pub mod app_collect;
pub mod app_text;
pub mod cli_run;
pub mod discover;
pub mod fetch;
#[doc(hidden)]
pub mod mount;
pub mod pipeline;
pub mod pipeline_entrypoints;
pub mod pipeline_facts;
pub mod pipeline_finish;
pub mod pipeline_occurrences;
pub mod pipeline_options;
pub mod pipeline_routes;
pub mod pipeline_selectors;
mod pipeline_selectors_core;
pub mod pipeline_setup;
pub use no_mistakes_playwright::analysis::pipeline_test_analysis;
pub mod pipeline_text_setup;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
pub mod pipeline_text_test_support;
pub mod route_reachability;
pub mod test_file;

pub use no_mistakes_playwright::analysis::{
    browser_setting_warnings, context, coverage, coverage_edges, duplicates, helper_references,
    output, routes_index, selectors_index, test_occurrence_edges, test_report, test_report_types,
    text_edges, text_types, types,
};
