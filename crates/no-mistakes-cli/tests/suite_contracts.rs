//! Contracts integration tests, linked in one harness.

#[path = "actions_rules_contract.rs"]
mod actions_rules_contract;
#[path = "support/architecture_validation.rs"]
mod architecture_validation;
#[path = "common/check_json_snapshot.rs"]
mod check_json_snapshot;
#[path = "ci_complexity_gate.rs"]
mod ci_complexity_gate;
#[path = "ci_coverage_patch_gate.rs"]
mod ci_coverage_patch_gate;
#[path = "cli_check_documented_suppressions.rs"]
mod cli_check_documented_suppressions;
#[path = "docs_coverage.rs"]
mod docs_coverage;
#[path = "docs_printed_configs.rs"]
mod docs_printed_configs;
#[path = "docs_queue_declines.rs"]
mod docs_queue_declines;
#[path = "support/docs_rule_pages.rs"]
mod docs_rule_pages;
#[path = "docs_rule_snippet_execution.rs"]
mod docs_rule_snippet_execution;
#[path = "docs_rule_targets.rs"]
mod docs_rule_targets;
#[path = "dynamodb_engine_contract.rs"]
mod dynamodb_engine_contract;
#[path = "impacted_checks_contract.rs"]
mod impacted_checks_contract;
#[path = "support/integration_suites.rs"]
mod integration_suites;
#[path = "invocation_contract.rs"]
mod invocation_contract;
#[cfg(feature = "mermaid-validation")]
#[path = "mermaid_validation.rs"]
mod mermaid_validation;
#[path = "native_fixture_references.rs"]
mod native_fixture_references;
#[path = "playwright_rules_contract.rs"]
mod playwright_rules_contract;
#[path = "postgres_engine_contract.rs"]
mod postgres_engine_contract;
#[path = "postgres_rules_contract.rs"]
mod postgres_rules_contract;
#[path = "postgres_sql_contract.rs"]
mod postgres_sql_contract;
#[path = "quality_rules_contract.rs"]
mod quality_rules_contract;
#[path = "queue_rules_contract.rs"]
mod queue_rules_contract;
#[path = "release_validate_cache.rs"]
mod release_validate_cache;
#[path = "rule_finding_api.rs"]
mod rule_finding_api;
#[path = "rule_kernel_contract.rs"]
mod rule_kernel_contract;
#[path = "common/saved_fixture.rs"]
mod saved_fixture;
#[path = "shared_facts.rs"]
mod shared_facts;
#[path = "testing_rules_contract.rs"]
mod testing_rules_contract;
#[path = "ts_analysis_contract.rs"]
mod ts_analysis_contract;
#[path = "ts_facts_contract.rs"]
mod ts_facts_contract;
#[path = "tsconfig_gate_contract.rs"]
mod tsconfig_gate_contract;
#[path = "workflow_topology_contract.rs"]
mod workflow_topology_contract;

use no_mistakes_core::{check_runner, codebase, config, test_support};
#[path = "support/registered/mod.rs"]
mod registered;
#[path = "../src/registration/mod.rs"]
mod registration;

#[test]
fn local_registration_table_builds() {
    let _ = registration::rules();
}
