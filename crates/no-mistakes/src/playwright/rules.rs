use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::rules::RuleFinding;
use crate::config::v2::NoMistakesConfig;
use crate::playwright::config;
use crate::playwright::playwright_tests;
use anyhow::Result;
use filter::filter_rule_findings;
pub use policy::configured;
use policy::unique_policy;
use selection::rule_selections;
use std::path::Path;

pub mod effort;
mod empty_roots;
mod fact_plan;
mod filter;
mod policy;
mod prepared;
mod prepared_entrypoints;
mod selection;
mod selection_check;
use selection_check::check_selection_with_facts;
mod standalone;
pub(crate) mod test_flow;
pub use test_flow::RULE_ID as PLAYWRIGHT_TEST_FLOW;

pub use fact_plan::{fact_plan_for_consumers, PlaywrightFactConsumers};
pub use prepared::PreparedPlaywrightRules;
pub use prepared_entrypoints::{
    fact_plan, prepare, prepare_from_snapshot, prepare_from_snapshot_with_catalog,
    prepare_from_snapshot_with_catalog_partial,
};
pub use standalone::check;

pub const PLAYWRIGHT_COVERAGE: &str = "playwright-coverage";
pub const PLAYWRIGHT_UNIQUE_TEST_IDS: &str = "playwright-unique-test-ids";
pub const PLAYWRIGHT_UNIQUE_HTML_IDS: &str = "playwright-unique-html-ids";
pub const PLAYWRIGHT_PREFER_TEST_ID_LOCATORS: &str = "playwright-prefer-test-id-locators";

pub struct PlaywrightCheckOutput {
    pub findings: Vec<RuleFinding>,
    pub advisories: Vec<RuleFinding>,
}

#[cfg(test)]
pub mod test_api;

pub fn check_with_facts_outcome(
    root: &Path,
    config_path: Option<&Path>,
    config: &NoMistakesConfig,
    facts: &CheckFactMap,
    session: &AnalysisSession,
) -> Result<PlaywrightCheckOutput> {
    let snapshot = crate::playwright::fsutil::VisiblePathSnapshot::new(root);
    check_with_facts_from_snapshot(root, config_path, config, facts, (&snapshot, session))
}

pub fn check_with_prepared_facts_outcome(
    root: &Path,
    _config_path: Option<&Path>,
    config: &NoMistakesConfig,
    facts: &CheckFactMap,
    (prepared, session): (&PreparedPlaywrightRules, &AnalysisSession),
) -> Result<PlaywrightCheckOutput> {
    let mut output = PlaywrightCheckOutput {
        findings: Vec::new(),
        advisories: Vec::new(),
    };
    for prepared_selection in &prepared.selections {
        let crate::codebase::check_outcome::Prerequisite::Ready(settings) =
            &prepared_selection.settings
        else {
            continue;
        };
        let next = check_selection_with_facts(
            root,
            config,
            facts,
            (prepared.snapshot.as_ref(), session),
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
    root: &Path,
    config_path: Option<&Path>,
    config: &NoMistakesConfig,
    facts: &CheckFactMap,
    (snapshot, session): (
        &crate::playwright::fsutil::VisiblePathSnapshot,
        &AnalysisSession,
    ),
) -> Result<PlaywrightCheckOutput> {
    let root_paths = snapshot.paths_for(root);
    let apps = crate::config::v2::frontend_apps(root, config, &root_paths)?;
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
        // Deliberately reloaded from `config_path` rather than derived from
        // `config` — see the doc comment on `standalone::check`.
        let settings = config::load_settings_from_visible(
            root,
            config_path,
            &[],
            selection.playwright_project.clone(),
            selection.app.clone(),
            snapshot,
        );
        let settings = settings?;
        let next = check_selection_with_facts(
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

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
