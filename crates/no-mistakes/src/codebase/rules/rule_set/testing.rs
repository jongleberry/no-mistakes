//! Thin testing rule evaluators registered by the facade above `no-mistakes-core`.

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ci_workflows::ParsedWorkflowSet;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::schema::{NoMistakesConfig, RuleDef};
use anyhow::Result;
use no_mistakes_rule_kernel::baseline::BaselineIndex;
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_testing_engine::coverage_patch::CoveragePatchRuleOptions;
use no_mistakes_testing_engine::vitest_ci_path_coverage::{
    CoverageUnit, Options as VitestCiPathCoverageOptions,
};
use no_mistakes_testing_engine::vitest_project_mapping::Options as VitestProjectMappingOptions;
use no_mistakes_testing_engine::vitest_project_merge::AnyFolder;
pub use no_mistakes_testing_engine::vitest_project_policy::{IncompleteFailure, PolicyDiagnostics};
use oxc_ast::ast::Program;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub type EmailDomainCheck =
    fn(&Path, &NoMistakesConfig, &RuleDef, &[PathBuf], &SourceStore) -> Result<Vec<RuleFinding>>;
pub type FixtureSizeCheck = fn(
    &Path,
    &NoMistakesConfig,
    &RuleDef,
    &[PathBuf],
    &SourceStore,
    Option<&AnalysisSession>,
) -> Result<(Vec<RuleFinding>, Vec<RuleFinding>)>;
pub type DependencyPinsScan =
    fn(&Path, &RuleDef, &[PathBuf], &SourceStore) -> Result<Vec<RuleFinding>>;
pub type ProjectMappingScan = fn(
    &Path,
    &VitestProjectMappingOptions,
    &[PathBuf],
    &[PathBuf],
    &[MappedVitestProject],
) -> Result<Vec<RuleFinding>>;
pub type PolicyEvaluate = fn(
    &Path,
    &RuleDef,
    &Path,
    BTreeSet<PathBuf>,
    &[PathBuf],
    &dyn PolicySourceAccess,
) -> Result<PolicyDiagnostics>;
pub type CorrespondenceScan = fn(&Path, &RuleDef, &str, &[PathBuf]) -> Result<Vec<RuleFinding>>;
pub type CiPathCoverageEval = fn(CiPathCoverageRequest<'_>) -> Result<CiPathCoverageOutcome>;
pub type CoveragePatchRequireRecords = fn(&Path, &[String], &SourceStore) -> Result<()>;
pub type CoveragePatchEvaluate =
    fn(CoveragePatchEvalRequest<'_>) -> Result<CoveragePatchEvalOutcome>;

pub struct CoveragePatchEvalRequest<'a> {
    pub root: &'a Path,
    pub options: &'a CoveragePatchRuleOptions,
    pub entry: Option<&'a str>,
    pub message: Option<&'a str>,
    pub policy: Unanalyzable,
    pub baseline: &'a BaselineIndex,
    pub changed_added: &'a BTreeMap<String, &'a BTreeSet<u32>>,
    pub sources: &'a SourceStore,
}

#[derive(Default)]
pub struct CoveragePatchEvalOutcome {
    pub findings: Vec<RuleFinding>,
    pub advisories: Vec<RuleFinding>,
    pub coverage_incomplete: bool,
    pub unproven_files: BTreeSet<String>,
    pub used_allowance_files: Vec<String>,
}

pub struct CiPathCoverageRequest<'a> {
    pub root: &'a Path,
    pub opts: &'a VitestCiPathCoverageOptions,
    pub files: &'a [PathBuf],
    pub all_files: &'a [PathBuf],
    pub workflows: &'a ParsedWorkflowSet,
    pub sources: &'a SourceStore,
    pub units: &'a [CoverageUnit],
    pub unfiltered: &'a dyn Fn() -> (String, usize),
}

#[derive(Default)]
pub struct CiPathCoverageOutcome {
    pub findings: Vec<RuleFinding>,
    pub unanalyzable: Vec<RuleFinding>,
}

#[derive(Debug, Clone)]
pub struct MappedVitestProject {
    pub name: String,
    pub explicit: bool,
    pub scope: Option<String>,
    pub include: Vec<String>,
    pub unproven_include: Vec<String>,
    pub any_folder: AnyFolder,
    pub exclude: Vec<String>,
}

pub trait PolicySourceAccess {
    fn read_lossy(&self, path: &Path) -> Option<Arc<str>>;
    fn read_strict(&self, path: &Path) -> Option<Arc<str>>;
    fn with_parsed_program_raw(
        &self,
        path: &Path,
        source: Arc<str>,
        f: &mut dyn FnMut(&Program<'_>, &str),
    ) -> bool;
}

pub struct TestingRules {
    pub coverage_patch: CoveragePatchRule,
    pub test_email_domain_policy: TestEmailDomainPolicyRule,
    pub test_fixture_size_cap: TestFixtureSizeCapRule,
    pub test_no_dependency_pins: TestNoDependencyPinsRule,
    pub vitest_ci_path_coverage: VitestCiPathCoverageRule,
    pub vitest_project_mapping: VitestProjectMappingRule,
    pub vitest_project_policy: VitestProjectPolicyRule,
    pub vitest_test_correspondence: VitestTestCorrespondenceRule,
}

pub struct CoveragePatchRule {
    pub require_records: CoveragePatchRequireRecords,
    pub evaluate: CoveragePatchEvaluate,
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
