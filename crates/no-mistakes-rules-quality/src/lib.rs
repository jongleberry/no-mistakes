//! Source and metric rule evaluators backed by `no-mistakes-metrics` and `no-mistakes-rule-kernel`.

pub mod agents_md_max_size;
pub mod complexity;
pub mod coverage_patch;
pub mod crap;
pub mod duplication;
pub mod file_extension_policy;
pub mod filesystem_candidates;
pub mod package_json_export_target_prefix;
pub mod package_json_nested_workspace_coverage;
pub mod package_json_registry_only;
pub mod package_json_required_fields;
pub mod package_json_workspace_coverage;
pub mod pnpm_overrides_ban;
pub mod pnpm_release_age_policy;
pub mod query_reached_per_item;
pub mod rust_source;
pub mod structured_config_policy;
pub mod subdirectories;
