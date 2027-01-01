//! Playwright rule hooks registered above `no-mistakes-core`.

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{CheckFactMap, PlaywrightFactPlan};
use crate::codebase::dependencies::graph::DepGraph;
use crate::codebase::rules::RuleFinding;
use crate::codebase::ts_resolver::{TsConfig, TsConfigCatalog};
use crate::codebase::ts_source::{SourceStore, VisiblePathSnapshot};
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use crate::playwright::rules::{
    PlaywrightCheckOutput, PlaywrightFactConsumers, PreparedPlaywrightRules,
};
use anyhow::Result;
use std::path::Path;
use std::sync::Arc;

pub type CheckWithFactsOutcome = fn(
    &Path,
    Option<&Path>,
    &NoMistakesConfig,
    &CheckFactMap,
    &AnalysisSession,
) -> Result<PlaywrightCheckOutput>;

pub type CheckWithPreparedFactsOutcome = fn(
    &Path,
    Option<&Path>,
    &NoMistakesConfig,
    &CheckFactMap,
    (&PreparedPlaywrightRules, &AnalysisSession),
) -> Result<PlaywrightCheckOutput>;

pub type FactPlanForConsumers = fn(
    &Path,
    Option<&Path>,
    &NoMistakesConfig,
    PlaywrightFactConsumers,
    Option<&VisiblePathSnapshot>,
) -> Result<Option<PlaywrightFactPlan>>;

pub type PrepareFromSnapshot = fn(
    &Path,
    Option<&Path>,
    &NoMistakesConfig,
    Arc<VisiblePathSnapshot>,
    Arc<TsConfig>,
) -> Result<Option<PreparedPlaywrightRules>>;

pub type PrepareFromSnapshotWithCatalog = fn(
    &Path,
    Option<&Path>,
    &NoMistakesConfig,
    Arc<VisiblePathSnapshot>,
    Arc<TsConfig>,
    Arc<TsConfigCatalog>,
    Arc<IndexedWorkspaceMap>,
) -> Result<Option<PreparedPlaywrightRules>>;

pub type ReportView = fn(
    &PreparedPlaywrightRules,
    Option<&str>,
    Option<&str>,
    bool,
) -> Option<(crate::playwright::config::Settings, PlaywrightFactPlan)>;

pub type TestFlowCheckPrepared = fn(
    &Path,
    &NoMistakesConfig,
    &CheckFactMap,
    Option<&PreparedPlaywrightRules>,
    Option<&DepGraph>,
    &AnalysisSession,
    &SourceStore,
) -> Result<Vec<RuleFinding>>;

pub struct PlaywrightRules {
    pub check: fn(&Path, Option<&Path>, &NoMistakesConfig) -> Result<Vec<RuleFinding>>,
    pub check_with_facts_outcome: CheckWithFactsOutcome,
    pub check_with_prepared_facts_outcome: CheckWithPreparedFactsOutcome,
    pub fact_plan_for_consumers: FactPlanForConsumers,
    pub prepare:
        fn(&Path, Option<&Path>, &NoMistakesConfig) -> Result<Option<PreparedPlaywrightRules>>,
    pub prepare_from_snapshot: PrepareFromSnapshot,
    pub prepare_from_snapshot_with_catalog: PrepareFromSnapshotWithCatalog,
    pub prepare_from_snapshot_with_catalog_partial: PrepareFromSnapshotWithCatalog,
    pub report_view: ReportView,
    pub record_check_failures: fn(&PreparedPlaywrightRules, &AnalysisSession),
    pub record_execution_analysis_gaps: fn(&PreparedPlaywrightRules, &Path, &AnalysisSession),
    pub test_flow_validate_options: fn(&RuleDef) -> Result<()>,
    pub test_flow_check_prepared: TestFlowCheckPrepared,
}
