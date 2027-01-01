use super::{
    selection::{projects_for_rule, RuleSelection},
    PreparedPlaywrightRules,
};
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::DepGraph;
use no_mistakes_core::codebase::rules::path_filter::RulePathFilter;
use no_mistakes_core::codebase::rules::RuleFinding;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::NoMistakesConfig;
use rayon::prelude::*;
use std::{collections::BTreeMap, path::Path, sync::Arc};

mod evaluate;
mod module;

#[cfg(test)]
mod tests;

pub use no_mistakes_playwright::test_flow::evaluate::RULE_ID;
use no_mistakes_playwright::test_flow::evaluate::{finding, DisallowedTargetPattern, FlowPolicy};

#[derive(Default, serde::Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct Options {
    registration_packages: Vec<String>,
    max_navigations_per_test: Option<usize>,
    disallowed_navigation_target_patterns: Vec<String>,
}

impl Options {
    pub(crate) fn compile_policy(&self) -> Result<FlowPolicy> {
        let mut disallowed_navigation_targets =
            Vec::with_capacity(self.disallowed_navigation_target_patterns.len());
        for pattern in &self.disallowed_navigation_target_patterns {
            if pattern.is_empty() {
                anyhow::bail!(
                    "{RULE_ID} options.disallowedNavigationTargetPatterns entries must be non-empty"
                );
            }
            let regex = regex::Regex::new(pattern).map_err(|error| {
                anyhow::anyhow!(
                    "{RULE_ID} options.disallowedNavigationTargetPatterns regex `{pattern}`: {error}"
                )
            })?;
            disallowed_navigation_targets
                .push(DisallowedTargetPattern::compile(pattern.clone(), regex));
        }
        Ok(FlowPolicy {
            max_navigations_per_test: self.max_navigations_per_test,
            disallowed_navigation_targets,
        })
    }
}

pub(super) struct Scope {
    pub filter: RulePathFilter,
    options: Options,
    policy: FlowPolicy,
}

pub(super) type Filters = [Arc<Scope>];
pub(super) type Scopes = BTreeMap<Option<String>, Vec<Arc<Scope>>>;

pub(super) fn path_filters(root: &Path, config: &NoMistakesConfig) -> Result<Scopes> {
    let mut scopes = Scopes::new();
    for rule in config.rule_applications(RULE_ID) {
        let projects = projects_for_rule(config, rule);
        let mut effective_rule = rule.clone();
        effective_rule.tests.playwright = projects.iter().flatten().cloned().collect();
        let options = rule.strict_rule_options::<Options>()?;
        let policy = options.compile_policy()?;
        let filter = Arc::new(Scope {
            filter: RulePathFilter::with_directory_scope(root, config, &effective_rule)?,
            options,
            policy,
        });
        for project in projects {
            scopes.entry(project).or_default().push(Arc::clone(&filter));
        }
    }
    Ok(scopes)
}

pub(super) fn scope_tests(
    scopes: &Scopes,
    config: &NoMistakesConfig,
    settings: &no_mistakes_core::playwright::config::Settings,
    files: &[no_mistakes_core::playwright::analysis::context::DiscoveredTestFile],
    plan: &mut no_mistakes_core::codebase::check_facts::PlaywrightFactPlan,
) {
    if let Some(filters) = scopes.get(&settings.project) {
        // All projects use the same tests.playwright declaration, including imported modules.
        plan.flow_navigation_helpers
            .clone_from(&config.tests.playwright.navigation_helpers);
        for scope in filters {
            for file in files
                .iter()
                .filter(|file| scope.filter.is_match(&file.path))
            {
                plan.include_flow_tests([file.path.clone()]);
                if !scope.options.registration_packages.is_empty() {
                    plan.flow_packages
                        .entry(file.path.clone())
                        .or_default()
                        .extend(scope.options.registration_packages.iter().cloned());
                }
                if !scope.policy.is_default() {
                    plan.flow_policies
                        .entry(file.path.clone())
                        .or_default()
                        .merge_from(&scope.policy);
                }
            }
        }
    }
}

impl RuleSelection {
    pub(super) fn selects_existing_rules(&self) -> bool {
        self.coverage
            || self.unique_test_ids
            || self.unique_html_ids
            || self.prefer_test_id_locators
    }
}

pub(super) fn validate_options(rule: &no_mistakes_core::config::v2::schema::RuleDef) -> Result<()> {
    rule.strict_rule_options::<Options>()?
        .compile_policy()
        .map(drop)
}

pub(crate) fn check_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    facts: &CheckFactMap,
    prepared: Option<&PreparedPlaywrightRules>,
    graph: Option<&DepGraph>,
    session: &no_mistakes_core::codebase::analysis_session::AnalysisSession,
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    if !config.rule_configured(RULE_ID) {
        return Ok(Vec::new());
    }
    if let (Some(prepared), Some(graph)) = (prepared, graph) {
        let plan = prepared.fact_plan_ref();
        let modules = module::Modules::new(facts, graph, session, plan);
        let mut findings = plan
            .flow_tests()
            .par_iter()
            .flat_map_iter(|file| evaluate::check_file(root, file, &modules, session, sources))
            .collect::<Vec<_>>();
        no_mistakes_core::codebase::rules::sort_findings(&mut findings);
        return Ok(findings);
    }
    if !session.partial_checks_enabled() {
        anyhow::bail!(
            "playwright-test-flow requires a prepared Playwright scope and canonical import graph"
        );
    }
    if session.check_consumer_ready(RULE_ID) {
        session.record_check_failure(
            no_mistakes_core::codebase::check_outcome::CheckFailure::new(
                RULE_ID,
                "prepared Playwright scope or canonical import graph is unavailable",
            ),
        );
    }
    Ok(Vec::new())
}
