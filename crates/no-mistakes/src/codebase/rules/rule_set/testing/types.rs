mod requests;
pub use requests::*;

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::DepGraph;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::schema::{NoMistakesConfig, RuleDef};
use anyhow::Result;
use no_mistakes_rule_kernel::baseline::BaselineIndex;
use no_mistakes_rule_kernel::config::rules::UnusedAllowPolicies;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_testing_engine::coverage_patch::CoveragePatchRuleOptions;
use no_mistakes_testing_engine::vitest_project_mapping::Options as VitestProjectMappingOptions;
use oxc_ast::ast::Program;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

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
pub type PolicyEvaluate =
    fn(
        &Path,
        &RuleDef,
        &Path,
        BTreeSet<PathBuf>,
        &[PathBuf],
        &dyn PolicySourceAccess,
    ) -> Result<no_mistakes_testing_engine::vitest_project_policy::PolicyDiagnostics>;
pub type CorrespondenceScan = fn(&Path, &RuleDef, &str, &[PathBuf]) -> Result<Vec<RuleFinding>>;
pub type CiPathCoverageEval = fn(CiPathCoverageRequest<'_>) -> Result<CiPathCoverageOutcome>;
pub type CoveragePatchRequireRecords =
    fn(&Path, &CoveragePatchRuleOptions, &SourceStore) -> Result<()>;
pub type CoveragePatchEvaluate =
    fn(CoveragePatchEvalRequest<'_>) -> Result<CoveragePatchEvalOutcome>;
pub type TestCorrespondenceCheck = fn(
    &Path,
    &NoMistakesConfig,
    &DepGraph,
    &[PathBuf],
    Option<&SourceStore>,
    &mut dyn CorrespondenceBaselines,
) -> Result<AnalysisDiagnostics>;
pub type DuplicateBodiesCheck = fn(
    &Path,
    &NoMistakesConfig,
    &[PathBuf],
    Option<&CheckFactMap>,
    &SourceStore,
    Option<&AnalysisSession>,
    bool,
) -> Result<AnalysisDiagnostics>;
pub type CollectTestBodies =
    fn(
        &oxc_semantic::Semantic<'_>,
        &str,
        &[no_mistakes_ts_facts::ast::Token],
    ) -> Vec<no_mistakes_testing_engine::test_no_duplicate_bodies::TestBody>;
pub type CollectReliability =
    for<'a> fn(
        no_mistakes_testing_engine::test_reliability::SourceDemand,
        &str,
        &'a Program<'a>,
        &oxc_semantic::Semantic<'a>,
    ) -> Vec<no_mistakes_testing_engine::test_reliability::Location>;
pub type CollectExportedProjectLists =
    for<'a> fn(
        &str,
        &'a Program<'a>,
        &oxc_semantic::Semantic<'a>,
    ) -> no_mistakes_testing_engine::test_reliability::ExportedProjectLists;
pub type HasLocalProjectListExports = fn(&Program<'_>) -> bool;
pub type LiveScanRustParsed = fn(
    String,
    std::result::Result<&syn::File, &syn::Error>,
    &no_mistakes_testing_engine::test_no_live_repository_scan::Options,
) -> (Vec<RuleFinding>, Vec<RuleFinding>);
pub type LiveScanNativeCheck =
    fn(&Path, &NoMistakesConfig, &[PathBuf], &SourceStore, bool) -> Result<AnalysisDiagnostics>;
pub struct LiveScanGraphRequest<'a> {
    pub root: &'a Path,
    pub config: &'a NoMistakesConfig,
    pub graph: &'a DepGraph,
    pub vitest: Option<&'a crate::codebase::rules::PreparedVitestProjectCatalog>,
    pub graph_files: &'a [PathBuf],
    pub facts: &'a CheckFactMap,
    pub tsconfig_catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
    pub prepared_graph: Option<&'a crate::codebase::dependencies::graph::PreparedGraphConfig>,
    pub session: Option<&'a AnalysisSession>,
}
pub type LiveScanGraphCheck = fn(LiveScanGraphRequest<'_>) -> Result<AnalysisDiagnostics>;
pub type TestNoSkipsCheck = fn(
    &Path,
    &NoMistakesConfig,
    &[PathBuf],
    &SourceStore,
    Option<&AnalysisSession>,
    bool,
) -> Result<AnalysisDiagnostics>;
pub type DynamicImportsStandaloneCheck =
    fn(&Path, &NoMistakesConfig, Option<&Path>) -> Result<Vec<RuleFinding>>;
pub type DynamicImportsWithFactsCheck =
    fn(&Path, &NoMistakesConfig, Option<&Path>, &CheckFactMap) -> Result<Vec<RuleFinding>>;
pub type DynamicImportsWithPreparedFactsCheck = fn(
    &Path,
    &NoMistakesConfig,
    &crate::codebase::ts_resolver::TsConfig,
    &CheckFactMap,
) -> Result<Vec<RuleFinding>>;
pub type DynamicImportsPreparedGraphCheck = fn(
    crate::codebase::rules::test_no_unmocked_dynamic_imports::PreparedFactsGraphRequest<'_>,
) -> Result<
    crate::codebase::rules::test_no_unmocked_dynamic_imports::PreparedDynamicFindings,
>;
pub type TestReliabilityCheck = fn(
    &str,
    &NoMistakesConfig,
    &crate::codebase::rules::test_reliability::Inputs<'_>,
    bool,
) -> Result<AnalysisDiagnostics>;

pub trait CorrespondenceBaselines {
    fn fail(&mut self);
    fn unused(&mut self, policies: &UnusedAllowPolicies) -> Vec<RuleFinding>;
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any;
}

pub struct CoveragePatchEvalRequest<'a> {
    pub root: &'a Path,
    pub facts: Option<&'a CheckFactMap>,
    pub options: &'a CoveragePatchRuleOptions,
    pub entry: Option<&'a str>,
    pub message: Option<&'a str>,
    pub policy: Unanalyzable,
    pub baseline: &'a BaselineIndex,
    pub changed_added: &'a BTreeMap<String, &'a BTreeSet<u32>>,
    pub sources: &'a SourceStore,
}
