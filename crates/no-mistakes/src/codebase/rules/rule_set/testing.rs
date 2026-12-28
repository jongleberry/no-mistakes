//! Thin testing rule evaluators registered by the facade above `no-mistakes-core`.

mod types;

use crate::config::v2::schema::RuleDef;
use anyhow::Result;
pub use no_mistakes_testing_engine::vitest_project_policy::{IncompleteFailure, PolicyDiagnostics};
pub use types::*;

pub struct TestingRules {
    pub coverage_patch: CoveragePatchRule,
    pub test_correspondence: TestCorrespondenceRule,
    pub test_email_domain_policy: TestEmailDomainPolicyRule,
    pub test_fixture_size_cap: TestFixtureSizeCapRule,
    pub test_no_dependency_pins: TestNoDependencyPinsRule,
    pub test_no_duplicate_bodies: TestNoDuplicateBodiesRule,
    pub test_no_live_repository_scan: TestNoLiveRepositoryScanRule,
    pub test_no_skips: TestNoSkipsRule,
    pub test_no_unmocked_dynamic_imports: TestNoUnmockedDynamicImportsRule,
    pub test_reliability: TestReliabilityRule,
    pub vitest_ci_path_coverage: VitestCiPathCoverageRule,
    pub vitest_project_mapping: VitestProjectMappingRule,
    pub vitest_project_policy: VitestProjectPolicyRule,
    pub vitest_test_correspondence: VitestTestCorrespondenceRule,
}

pub struct CoveragePatchRule {
    pub require_records: CoveragePatchRequireRecords,
    pub evaluate: CoveragePatchEvaluate,
}

pub struct TestCorrespondenceRule {
    pub new_baselines: fn() -> Box<dyn CorrespondenceBaselines>,
    pub check: TestCorrespondenceCheck,
}

pub struct TestEmailDomainPolicyRule {
    pub check_application: EmailDomainCheck,
}

pub struct TestFixtureSizeCapRule {
    pub validate: fn(&RuleDef) -> Result<()>,
    /// Returns `(raw_findings, stale_audit_findings)`.
    pub check_application: FixtureSizeCheck,
}

pub struct TestNoDependencyPinsRule {
    pub validate: fn(&RuleDef) -> Result<()>,
    pub scan_with_sources: DependencyPinsScan,
}

pub struct TestNoDuplicateBodiesRule {
    pub diagnostics_prepared: DuplicateBodiesCheck,
    pub collect_test_bodies: CollectTestBodies,
}

#[derive(Clone, Copy)]
pub struct TestNoLiveRepositoryScanRule {
    pub scan_rust_parsed: LiveScanRustParsed,
    pub check_rust: LiveScanNativeCheck,
    pub check_native: LiveScanNativeCheck,
    pub check_with_graph: LiveScanGraphCheck,
}

pub struct TestNoSkipsRule {
    pub diagnostics_prepared: TestNoSkipsCheck,
}

#[derive(Clone, Copy)]
pub struct TestNoUnmockedDynamicImportsRule {
    pub check_standalone: DynamicImportsStandaloneCheck,
    pub check_with_facts: DynamicImportsWithFactsCheck,
    pub check_with_prepared_facts: DynamicImportsWithPreparedFactsCheck,
    pub check_prepared_graph: DynamicImportsPreparedGraphCheck,
}

pub struct TestReliabilityRule {
    pub diagnostics_prepared: TestReliabilityCheck,
    pub collect_reliability: CollectReliability,
    pub has_local_project_list_exports: HasLocalProjectListExports,
    pub collect_exported_project_lists: CollectExportedProjectLists,
}

pub struct VitestCiPathCoverageRule {
    pub evaluate: CiPathCoverageEval,
}

pub struct VitestProjectMappingRule {
    pub scan_projects: ProjectMappingScan,
}

pub struct VitestProjectPolicyRule {
    pub evaluate_application: PolicyEvaluate,
}

pub struct VitestTestCorrespondenceRule {
    pub validate: fn(&RuleDef) -> Result<()>,
    pub scope_and_scan: CorrespondenceScan,
}
