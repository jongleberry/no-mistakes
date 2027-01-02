//! Fallback stubs used when `no-mistakes-core` runs without the registered facade.

use super::PlaywrightRules;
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

fn noop_check(_: &Path, _: Option<&Path>, _: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    Ok(Vec::new())
}

fn noop_check_with_facts_outcome(
    _: &Path,
    _: Option<&Path>,
    _: &NoMistakesConfig,
    _: &CheckFactMap,
    _: &AnalysisSession,
) -> Result<PlaywrightCheckOutput> {
    Ok(PlaywrightCheckOutput {
        findings: Vec::new(),
        advisories: Vec::new(),
    })
}

fn noop_check_with_prepared_facts_outcome(
    _: &Path,
    _: Option<&Path>,
    _: &NoMistakesConfig,
    _: &CheckFactMap,
    _: (&PreparedPlaywrightRules, &AnalysisSession),
) -> Result<PlaywrightCheckOutput> {
    Ok(PlaywrightCheckOutput {
        findings: Vec::new(),
        advisories: Vec::new(),
    })
}

fn noop_fact_plan_for_consumers(
    _: &Path,
    _: Option<&Path>,
    _: &NoMistakesConfig,
    _: PlaywrightFactConsumers,
    _: Option<&VisiblePathSnapshot>,
) -> Result<Option<PlaywrightFactPlan>> {
    Ok(None)
}

fn noop_prepare(
    _: &Path,
    _: Option<&Path>,
    _: &NoMistakesConfig,
) -> Result<Option<PreparedPlaywrightRules>> {
    Ok(None)
}

fn noop_prepare_from_snapshot(
    _: &Path,
    _: Option<&Path>,
    _: &NoMistakesConfig,
    _: Arc<VisiblePathSnapshot>,
    _: Arc<TsConfig>,
) -> Result<Option<PreparedPlaywrightRules>> {
    Ok(None)
}

fn noop_prepare_from_snapshot_with_catalog(
    _: &Path,
    _: Option<&Path>,
    _: &NoMistakesConfig,
    _: Arc<VisiblePathSnapshot>,
    _: Arc<TsConfig>,
    _: Arc<TsConfigCatalog>,
    _: Arc<IndexedWorkspaceMap>,
) -> Result<Option<PreparedPlaywrightRules>> {
    Ok(None)
}

fn noop_report_view(
    _: &PreparedPlaywrightRules,
    _: Option<&str>,
    _: Option<&str>,
    _: bool,
) -> Option<(crate::playwright::config::Settings, PlaywrightFactPlan)> {
    None
}

fn noop_record_check_failures(_: &PreparedPlaywrightRules, _: &AnalysisSession) {}

fn noop_record_execution_analysis_gaps(_: &PreparedPlaywrightRules, _: &Path, _: &AnalysisSession) {
}

fn noop_validate_options(_: &RuleDef) -> Result<()> {
    Ok(())
}

fn noop_test_flow_check_prepared(
    _: &Path,
    _: &NoMistakesConfig,
    _: &CheckFactMap,
    _: Option<&PreparedPlaywrightRules>,
    _: Option<&DepGraph>,
    _: &AnalysisSession,
    _: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    Ok(Vec::new())
}

pub(super) const CORE_FALLBACK: PlaywrightRules = PlaywrightRules {
    check: noop_check,
    check_with_facts_outcome: noop_check_with_facts_outcome,
    check_with_prepared_facts_outcome: noop_check_with_prepared_facts_outcome,
    fact_plan_for_consumers: noop_fact_plan_for_consumers,
    prepare: noop_prepare,
    prepare_from_snapshot: noop_prepare_from_snapshot,
    prepare_from_snapshot_with_catalog: noop_prepare_from_snapshot_with_catalog,
    prepare_from_snapshot_with_catalog_partial: noop_prepare_from_snapshot_with_catalog,
    report_view: noop_report_view,
    record_check_failures: noop_record_check_failures,
    record_execution_analysis_gaps: noop_record_execution_analysis_gaps,
    test_flow_validate_options: noop_validate_options,
    test_flow_check_prepared: noop_test_flow_check_prepared,
};
