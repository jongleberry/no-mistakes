use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{CheckFactMap, PlaywrightFactPlan};
use crate::codebase::rules::{rule_set, RuleFinding};
use crate::codebase::ts_resolver::{TsConfig, TsConfigCatalog};
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use crate::config::v2::NoMistakesConfig;
use crate::playwright::fsutil::VisiblePathSnapshot;
use anyhow::Result;
use std::path::Path;
use std::sync::Arc;

mod prepared_type;
pub use prepared_type::PreparedPlaywrightRules;

pub use no_mistakes_playwright::test_flow::evaluate::RULE_ID as PLAYWRIGHT_TEST_FLOW;

pub const PLAYWRIGHT_COVERAGE: &str = "playwright-coverage";
pub const PLAYWRIGHT_UNIQUE_TEST_IDS: &str = "playwright-unique-test-ids";
pub const PLAYWRIGHT_UNIQUE_HTML_IDS: &str = "playwright-unique-html-ids";
pub const PLAYWRIGHT_PREFER_TEST_ID_LOCATORS: &str = "playwright-prefer-test-id-locators";

pub mod effort {}

pub(crate) mod test_flow {
    use crate::codebase::analysis_session::AnalysisSession;
    use crate::codebase::check_facts::CheckFactMap;
    use crate::codebase::dependencies::graph::DepGraph;
    use crate::codebase::rules::{rule_set, RuleFinding};
    use crate::codebase::ts_source::SourceStore;
    use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
    use anyhow::Result;
    use std::path::Path;

    pub(crate) fn validate_options(rule: &RuleDef) -> Result<()> {
        (rule_set::web().playwright.test_flow_validate_options)(rule)
    }

    pub(crate) fn check_prepared(
        root: &Path,
        config: &NoMistakesConfig,
        facts: &CheckFactMap,
        prepared: Option<&super::PreparedPlaywrightRules>,
        graph: Option<&DepGraph>,
        session: &AnalysisSession,
        sources: &SourceStore,
    ) -> Result<Vec<RuleFinding>> {
        (rule_set::web().playwright.test_flow_check_prepared)(
            root, config, facts, prepared, graph, session, sources,
        )
    }
}

pub struct PlaywrightCheckOutput {
    pub findings: Vec<RuleFinding>,
    pub advisories: Vec<RuleFinding>,
}

#[derive(Clone, Copy, Default)]
pub struct PlaywrightFactConsumers {
    pub graph_selectors: bool,
    pub graph_routes: bool,
}

pub fn configured(config: &NoMistakesConfig) -> bool {
    config.rule_configured(PLAYWRIGHT_TEST_FLOW)
        || config.rule_configured(PLAYWRIGHT_COVERAGE)
        || config.rule_configured(PLAYWRIGHT_UNIQUE_TEST_IDS)
        || config.rule_configured(PLAYWRIGHT_UNIQUE_HTML_IDS)
        || config.rule_configured(PLAYWRIGHT_PREFER_TEST_ID_LOCATORS)
}

pub fn check(
    root: &Path,
    config_path: Option<&Path>,
    config: &NoMistakesConfig,
) -> Result<Vec<RuleFinding>> {
    (rule_set::web().playwright.check)(root, config_path, config)
}

pub fn check_with_facts_outcome(
    root: &Path,
    config_path: Option<&Path>,
    config: &NoMistakesConfig,
    facts: &CheckFactMap,
    session: &AnalysisSession,
) -> Result<PlaywrightCheckOutput> {
    (rule_set::web().playwright.check_with_facts_outcome)(root, config_path, config, facts, session)
}

pub fn check_with_prepared_facts_outcome(
    root: &Path,
    config_path: Option<&Path>,
    config: &NoMistakesConfig,
    facts: &CheckFactMap,
    prepared: (&PreparedPlaywrightRules, &AnalysisSession),
) -> Result<PlaywrightCheckOutput> {
    (rule_set::web().playwright.check_with_prepared_facts_outcome)(
        root,
        config_path,
        config,
        facts,
        prepared,
    )
}

#[doc(hidden)]
pub fn fact_plan_for_consumers(
    root: &Path,
    config_path: Option<&Path>,
    config: &NoMistakesConfig,
    consumers: PlaywrightFactConsumers,
    visible_paths: Option<&VisiblePathSnapshot>,
) -> Result<Option<PlaywrightFactPlan>> {
    (rule_set::web().playwright.fact_plan_for_consumers)(
        root,
        config_path,
        config,
        consumers,
        visible_paths,
    )
}

pub fn prepare(
    root: &Path,
    config_path: Option<&Path>,
    config: &NoMistakesConfig,
) -> Result<Option<PreparedPlaywrightRules>> {
    (rule_set::web().playwright.prepare)(root, config_path, config)
}

#[doc(hidden)]
pub fn prepare_from_snapshot(
    root: &Path,
    config_path: Option<&Path>,
    config: &NoMistakesConfig,
    snapshot: Arc<VisiblePathSnapshot>,
    tsconfig: Arc<TsConfig>,
) -> Result<Option<PreparedPlaywrightRules>> {
    (rule_set::web().playwright.prepare_from_snapshot)(
        root,
        config_path,
        config,
        snapshot,
        tsconfig,
    )
}

#[doc(hidden)]
pub fn prepare_from_snapshot_with_catalog(
    root: &Path,
    config_path: Option<&Path>,
    config: &NoMistakesConfig,
    snapshot: Arc<VisiblePathSnapshot>,
    tsconfig: Arc<TsConfig>,
    tsconfig_catalog: Arc<TsConfigCatalog>,
    workspace: Arc<IndexedWorkspaceMap>,
) -> Result<Option<PreparedPlaywrightRules>> {
    (rule_set::web()
        .playwright
        .prepare_from_snapshot_with_catalog)(
        root,
        config_path,
        config,
        snapshot,
        tsconfig,
        tsconfig_catalog,
        workspace,
    )
}

pub fn prepare_from_snapshot_with_catalog_partial(
    root: &Path,
    config_path: Option<&Path>,
    config: &NoMistakesConfig,
    snapshot: Arc<VisiblePathSnapshot>,
    tsconfig: Arc<TsConfig>,
    tsconfig_catalog: Arc<TsConfigCatalog>,
    workspace: Arc<IndexedWorkspaceMap>,
) -> Result<Option<PreparedPlaywrightRules>> {
    (rule_set::web()
        .playwright
        .prepare_from_snapshot_with_catalog_partial)(
        root,
        config_path,
        config,
        snapshot,
        tsconfig,
        tsconfig_catalog,
        workspace,
    )
}

pub fn fact_plan(
    root: &Path,
    config_path: Option<&Path>,
    config: &NoMistakesConfig,
) -> Result<Option<PlaywrightFactPlan>> {
    Ok(prepare(root, config_path, config)?.map(|prepared| prepared.fact_plan()))
}
