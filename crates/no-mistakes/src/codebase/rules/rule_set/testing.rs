//! Thin testing rule evaluators registered by the facade above `no-mistakes-core`.

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::schema::{NoMistakesConfig, RuleDef};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_testing_engine::vitest_project_mapping::Options as VitestProjectMappingOptions;
use no_mistakes_testing_engine::vitest_project_merge::AnyFolder;
pub use no_mistakes_testing_engine::vitest_project_policy::{IncompleteFailure, PolicyDiagnostics};
use oxc_ast::ast::Program;
use std::collections::BTreeSet;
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
    pub test_email_domain_policy: TestEmailDomainPolicyRule,
    pub test_fixture_size_cap: TestFixtureSizeCapRule,
    pub test_no_dependency_pins: TestNoDependencyPinsRule,
    pub vitest_project_mapping: VitestProjectMappingRule,
    pub vitest_project_policy: VitestProjectPolicyRule,
    pub vitest_test_correspondence: VitestTestCorrespondenceRule,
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
