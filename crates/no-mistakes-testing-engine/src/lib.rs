//! Shared source facts, test filters, and project configuration for analysis and rules.

pub mod coverage_patch;
pub mod coverage_producer_assertion_owner;
pub mod csharp_usings;
pub mod ids;
pub mod test_correspondence;
pub mod test_email_domain_policy;
pub mod test_module;
pub mod test_no_duplicate_bodies;
pub mod test_no_live_repository_scan;
pub mod test_no_skips;
pub mod test_no_unmocked_dynamic_imports;
pub mod test_reliability;
pub mod vitest_ci_path_coverage;
pub mod vitest_default_excludes;
pub mod vitest_project_mapping;
pub mod vitest_project_merge;
pub mod vitest_project_policy;
