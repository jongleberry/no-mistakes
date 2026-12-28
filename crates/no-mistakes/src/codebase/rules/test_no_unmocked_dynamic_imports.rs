#[cfg(test)]
pub(crate) mod ast {
    pub use no_mistakes_testing_engine::test_no_unmocked_dynamic_imports::dynamic_imports::{
        DynamicImport, TestFacts,
    };
}
#[doc(hidden)]
pub mod config;
mod with_facts;

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::DepGraph;
use crate::codebase::rules::rule_set;
use crate::codebase::ts_resolver::{TsConfig, TsConfigCatalog};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use no_mistakes_testing_engine::ids::TEST_NO_UNMOCKED_DYNAMIC_IMPORTS as RULE_ID;
use std::path::Path;
use std::sync::Arc;
#[doc(hidden)]
pub use with_facts::runner_configs::ensure as supplement_runner_facts;

#[doc(hidden)]
pub struct PreparedDynamicFindings {
    pub findings: Vec<RuleFinding>,
    pub suppression_sources: Vec<Option<String>>,
    pub advisories: Vec<RuleFinding>,
}

#[doc(hidden)]
pub struct PreparedFactsGraphRequest<'a> {
    pub root: &'a Path,
    pub config: &'a NoMistakesConfig,
    pub tsconfig_catalog: &'a TsConfigCatalog,
    pub shared: &'a CheckFactMap,
    pub graph: &'a DepGraph,
    pub session: &'a Arc<AnalysisSession>,
    pub sources: &'a SourceStore,
    pub defer_suppression: bool,
}

pub fn check(
    root: &Path,
    config: &NoMistakesConfig,
    tsconfig_path: Option<&Path>,
) -> Result<Vec<RuleFinding>> {
    (rule_set::testing()
        .test_no_unmocked_dynamic_imports
        .check_standalone)(root, config, tsconfig_path)
}

pub fn check_with_facts(
    root: &Path,
    config: &NoMistakesConfig,
    tsconfig_path: Option<&Path>,
    shared: &CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    (rule_set::testing()
        .test_no_unmocked_dynamic_imports
        .check_with_facts)(root, config, tsconfig_path, shared)
}

#[doc(hidden)]
pub fn check_with_prepared_facts(
    root: &Path,
    config: &NoMistakesConfig,
    tsconfig: &TsConfig,
    shared: &CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    (rule_set::testing()
        .test_no_unmocked_dynamic_imports
        .check_with_prepared_facts)(root, config, tsconfig, shared)
}

pub(crate) fn check_with_prepared_facts_graph_and_session_with_suppression(
    request: PreparedFactsGraphRequest<'_>,
) -> Result<PreparedDynamicFindings> {
    (rule_set::testing()
        .test_no_unmocked_dynamic_imports
        .check_prepared_graph)(request)
}
