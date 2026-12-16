//! Source and metric rule evaluators backed by `no-mistakes-metrics` and `no-mistakes-rule-kernel`.

pub mod swift_no_raw_print;
pub mod swift_no_unguarded_darwin_import;
pub mod swift_viewmodel_main_actor;

pub mod agents_md_max_size;
pub mod complexity;
pub mod coverage_patch;
pub mod crap;
pub mod csp_allowed_origins;
pub mod duplication;
pub mod file_extension_policy;
pub mod filesystem_candidates;
pub mod finite_set_consistency;
pub mod markdown_child_links;
pub mod markdown_eval_tests;
pub mod markdown_facts;
pub mod markdown_link_display_text;
pub mod markdown_mermaid_validation;
pub mod markdown_reachability;
pub mod markdown_scope;
pub mod markdown_structure_budget;
pub mod md_links;
pub mod mermaid_validation;
pub mod package_json_export_target_prefix;
pub mod package_json_nested_workspace_coverage;
pub mod package_json_registry_only;
pub mod package_json_required_fields;
pub mod package_json_workspace_coverage;
pub mod pnpm_overrides_ban;
pub mod pnpm_release_age_policy;
pub mod query_reached_per_item;
pub mod required_companion_imports;
pub mod rust_source;
pub mod structured_config_policy;
pub mod subdirectories;
