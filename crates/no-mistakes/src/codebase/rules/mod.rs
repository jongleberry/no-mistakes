pub mod advisory_rules;
pub mod allow_audit;
mod byte_prefilter;
#[doc(hidden)]
pub mod call_policy;
#[doc(hidden)]
pub mod catalog_rule;
#[doc(hidden)]
pub mod config_diagnostic;
#[doc(hidden)]
pub mod configured_root;
#[doc(hidden)]
pub mod disable_directive_audit;
pub(in crate::codebase) mod empty_replay;
mod entrypoints;
#[doc(hidden)]
pub mod file_diagnostics;
mod file_matching;
pub mod filesystem_dispatch;
mod finding;
mod github_actions_host;
#[doc(hidden)]
pub mod graph_source_prerequisites;
#[doc(hidden)]
pub mod host;
mod ids;
#[doc(hidden)]
pub mod lexical_mask;
#[doc(hidden)]
pub mod runtime_aliases;
pub(crate) use lexical_mask::{csharp_code_mask, swift_code_mask, swift_declaration_mask};
pub mod entry_messages;
#[doc(hidden)]
pub mod manifest_analysis;
#[doc(hidden)]
pub mod masked_source;
mod native_sql_advice;
pub mod path_filter;
mod playwright_project_catalog;
#[doc(hidden)]
pub mod postgres_hooks;
#[doc(hidden)]
pub mod prepared_facts;
mod prepared_postgres_scan;
mod reexports;
mod rule_context;
pub mod rule_groups;
#[doc(hidden)]
pub mod rule_ids;
pub mod rule_selectors;
#[doc(hidden)]
pub mod rule_set;
pub mod rule_skills;
#[doc(hidden)]
pub mod run;
#[cfg(feature = "test-support")]
pub(crate) use run::graph_rule_findings_with_session;
mod runner_project_catalog;
#[doc(hidden)]
pub mod selected_files;
#[doc(hidden)]
pub mod sort_findings;
#[doc(hidden)]
pub mod source_access;
mod sql_glob_rules;
#[doc(hidden)]
pub mod standalone_migration;
#[doc(hidden)]
pub mod suppression;
#[doc(hidden)]
pub mod target_roots;
mod target_warnings;
#[doc(hidden)]
pub mod validate_options;
mod variant_findings;
#[doc(hidden)]
pub mod vitest_project_catalog;

include!("mod_docs.rs");
include!("mod_github_actions.rs");
include!("mod_languages_and_code.rs");
include!("mod_packages_and_config.rs");
include!("mod_postgres.rs");
include!("mod_testing.rs");

pub use reexports::*;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod postgres_executor_options_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "prepared_facts/tests.rs"]
mod prepared_facts_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod query_reached_per_item_prepared_tests;
#[cfg(test)]
mod sql_rule_observer_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod suppression_absolute_paths_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod suppression_source_filter_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod suppression_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod target_roots_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;

#[cfg(feature = "test-support")]
pub use run::collect_rate_limit;
