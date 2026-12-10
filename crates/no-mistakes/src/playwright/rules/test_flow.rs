use super::{
    selection::{projects_for_rule, RuleSelection},
    PreparedPlaywrightRules,
};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::DepGraph;
use crate::codebase::rules::path_filter::RulePathFilter;
use crate::codebase::rules::RuleFinding;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use rayon::prelude::*;
use std::path::Path;

mod evaluate;
mod module;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

pub const RULE_ID: &str = "playwright-test-flow";

fn check(
    root: &Path,
    config: &NoMistakesConfig,
    facts: &CheckFactMap,
    prepared: &PreparedPlaywrightRules,
    graph: &DepGraph,
    session: &crate::codebase::analysis_session::AnalysisSession,
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    let scopes = path_filters(root, config)?;
    let mut findings = Vec::new();
    for selection in &prepared.selections {
        if !selection.selection.test_flow {
            continue;
        }
        let crate::codebase::check_outcome::Prerequisite::Ready(settings) = &selection.settings
        else {
            continue;
        };
        let Some(filters) = scopes.get(&settings.project) else {
            continue;
        };
        if let Some((files, _)) = facts.playwright_test_selection(settings) {
            findings.extend(
                files
                    .par_iter()
                    .filter(|file| filters.iter().any(|filter| filter.is_match(&file.path)))
                    .flat_map_iter(|file| {
                        evaluate::check_file(root, &file.path, facts, graph, session, sources)
                    })
                    .collect::<Vec<_>>(),
            );
        }
    }
    crate::codebase::rules::sort_findings(&mut findings);
    Ok(findings)
}

fn path_filters(
    root: &Path,
    config: &NoMistakesConfig,
) -> Result<std::collections::BTreeMap<Option<String>, Vec<RulePathFilter>>> {
    let mut scopes = std::collections::BTreeMap::<_, Vec<_>>::new();
    for rule in config.rule_applications(RULE_ID) {
        let projects = projects_for_rule(config, rule);
        let mut effective_rule = rule.clone();
        effective_rule.tests.playwright = projects.iter().flatten().cloned().collect();
        for project in projects {
            scopes.entry(project).or_default().push(RulePathFilter::new(
                root,
                config,
                &effective_rule,
            )?);
        }
    }
    Ok(scopes)
}

pub(super) fn scope_tests(
    root: &Path,
    config: &NoMistakesConfig,
    settings: &crate::playwright::config::Settings,
    files: &[crate::playwright::analysis::context::DiscoveredTestFile],
    plan: &mut crate::codebase::check_facts::PlaywrightFactPlan,
) -> Result<()> {
    if let Some(filters) = path_filters(root, config)?.get(&settings.project) {
        plan.include_flow_tests(
            files
                .iter()
                .filter(|file| filters.iter().any(|filter| filter.is_match(&file.path)))
                .map(|file| file.path.clone()),
        );
    }
    Ok(())
}

impl RuleSelection {
    pub(super) fn selects_existing_rules(&self) -> bool {
        self.coverage
            || self.unique_test_ids
            || self.unique_html_ids
            || self.prefer_test_id_locators
    }
}

fn finding(root: &Path, file: &Path, line: u32, message: &str) -> RuleFinding {
    RuleFinding {
        rule: RULE_ID.to_string(),
        file: crate::playwright::fsutil::relative_string(root, file),
        line: line as usize,
        message: message.to_string(),
        import: None,
        target: None,
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}

pub(crate) fn check_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    facts: &CheckFactMap,
    prepared: Option<&PreparedPlaywrightRules>,
    graph: Option<&DepGraph>,
    session: &crate::codebase::analysis_session::AnalysisSession,
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    if !config.rule_configured(RULE_ID) {
        return Ok(Vec::new());
    }
    if let (Some(prepared), Some(graph)) = (prepared, graph) {
        return check(root, config, facts, prepared, graph, session, sources);
    }
    if !session.partial_checks_enabled() {
        anyhow::bail!(
            "playwright-test-flow requires a prepared Playwright scope and canonical import graph"
        );
    }
    if session.check_consumer_ready(RULE_ID) {
        session.record_check_failure(crate::codebase::check_outcome::CheckFailure::new(
            RULE_ID,
            "prepared Playwright scope or canonical import graph is unavailable",
        ));
    }
    Ok(Vec::new())
}
