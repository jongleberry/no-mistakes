//! Playwright rule implementations registered above `no-mistakes-core`.

use no_mistakes_core::codebase::rules::rule_set::PlaywrightRules;
use no_mistakes_core::config::v2::NoMistakesConfig;

pub mod effort;
mod empty_roots;
mod fact_plan;
mod filter;
mod policy;
mod prepared;
mod prepared_entrypoints;
mod selection;
mod selection_check;
mod standalone;
pub(crate) mod test_flow;

pub use fact_plan::{fact_plan_for_consumers, PlaywrightFactConsumers};
pub use no_mistakes_core::playwright::rules::{
    PlaywrightCheckOutput, PreparedPlaywrightRules, PLAYWRIGHT_COVERAGE,
    PLAYWRIGHT_PREFER_TEST_ID_LOCATORS, PLAYWRIGHT_TEST_FLOW, PLAYWRIGHT_UNIQUE_HTML_IDS,
    PLAYWRIGHT_UNIQUE_TEST_IDS,
};
pub use policy::configured;
pub use prepared_entrypoints::{
    fact_plan, prepare, prepare_from_snapshot, prepare_from_snapshot_with_catalog,
    prepare_from_snapshot_with_catalog_partial,
};
use selection::rule_selections;
pub use standalone::check;

#[cfg(test)]
pub mod test_api;

#[cfg(test)]
mod tests;

pub fn check_with_facts_outcome(
    root: &std::path::Path,
    config_path: Option<&std::path::Path>,
    config: &NoMistakesConfig,
    facts: &no_mistakes_core::codebase::check_facts::CheckFactMap,
    session: &no_mistakes_core::codebase::analysis_session::AnalysisSession,
) -> anyhow::Result<PlaywrightCheckOutput> {
    let snapshot = no_mistakes_core::playwright::fsutil::VisiblePathSnapshot::new(root);
    check_with_facts_from_snapshot(root, config_path, config, facts, (&snapshot, session))
}

pub fn check_with_prepared_facts_outcome(
    root: &std::path::Path,
    _config_path: Option<&std::path::Path>,
    config: &NoMistakesConfig,
    facts: &no_mistakes_core::codebase::check_facts::CheckFactMap,
    (prepared, session): (
        &PreparedPlaywrightRules,
        &no_mistakes_core::codebase::analysis_session::AnalysisSession,
    ),
) -> anyhow::Result<PlaywrightCheckOutput> {
    let Some(state) = prepared::downcast_state(prepared) else {
        return Ok(PlaywrightCheckOutput {
            findings: Vec::new(),
            advisories: Vec::new(),
        });
    };
    let mut output = PlaywrightCheckOutput {
        findings: Vec::new(),
        advisories: Vec::new(),
    };
    for prepared_selection in &state.selections {
        let no_mistakes_core::codebase::check_outcome::Prerequisite::Ready(settings) =
            &prepared_selection.settings
        else {
            continue;
        };
        let next = selection_check::check_selection_with_facts(
            root,
            config,
            facts,
            (state.snapshot.as_ref(), session),
            &prepared_selection.selection,
            settings,
        )?;
        output.findings.extend(next.findings);
        output.advisories.extend(next.advisories);
    }
    output.findings.sort();
    output.findings.dedup();
    output.advisories.sort();
    output.advisories.dedup();
    Ok(output)
}

fn check_with_facts_from_snapshot(
    root: &std::path::Path,
    config_path: Option<&std::path::Path>,
    config: &NoMistakesConfig,
    facts: &no_mistakes_core::codebase::check_facts::CheckFactMap,
    (snapshot, session): (
        &no_mistakes_core::playwright::fsutil::VisiblePathSnapshot,
        &no_mistakes_core::codebase::analysis_session::AnalysisSession,
    ),
) -> anyhow::Result<PlaywrightCheckOutput> {
    let root_paths = snapshot.paths_for(root);
    let apps = no_mistakes_core::config::v2::frontend_apps(root, config, &root_paths)?;
    let selections = rule_selections(config, &apps)?;
    if selections.is_empty() {
        return Ok(PlaywrightCheckOutput {
            findings: Vec::new(),
            advisories: Vec::new(),
        });
    }
    let mut output = PlaywrightCheckOutput {
        findings: Vec::new(),
        advisories: Vec::new(),
    };
    for selection in selections {
        let settings = no_mistakes_core::playwright::config::load_settings_from_visible(
            root,
            config_path,
            &[],
            selection.playwright_project.clone(),
            selection.app.clone(),
            snapshot,
        )?;
        let next = selection_check::check_selection_with_facts(
            root,
            config,
            facts,
            (snapshot, session),
            &selection,
            &settings,
        )?;
        output.findings.extend(next.findings);
        output.advisories.extend(next.advisories);
    }
    output.findings.sort();
    output.findings.dedup();
    output.advisories.sort();
    output.advisories.dedup();
    Ok(output)
}

pub const RULES: PlaywrightRules = PlaywrightRules {
    check: standalone::check,
    check_with_facts_outcome,
    check_with_prepared_facts_outcome,
    fact_plan_for_consumers: fact_plan::fact_plan_for_consumers,
    prepare: prepared_entrypoints::prepare,
    prepare_from_snapshot: prepared_entrypoints::prepare_from_snapshot,
    prepare_from_snapshot_with_catalog: prepared_entrypoints::prepare_from_snapshot_with_catalog,
    prepare_from_snapshot_with_catalog_partial:
        prepared_entrypoints::prepare_from_snapshot_with_catalog_partial,
    report_view: prepared_entrypoints::report_view,
    record_check_failures: prepared::record_check_failures,
    record_execution_analysis_gaps: prepared::record_execution_analysis_gaps,
    test_flow_validate_options: test_flow::validate_options,
    test_flow_check_prepared: test_flow::check_prepared,
};
