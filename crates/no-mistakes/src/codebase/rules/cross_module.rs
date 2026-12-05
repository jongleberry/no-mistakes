use super::analysis_policy::AnalysisDiagnostics;
use super::RuleFinding;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig, Unanalyzable};
use anyhow::Result;
use rayon::prelude::*;
use std::path::Path;

mod components;
mod exports;
mod never;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

pub(crate) use components::RULE_ID as COMPONENT_SPREADS;
pub(crate) use never::RULE_ID as NEVER_REEXPORTS;
pub(crate) const RULES: [&str; 2] = [NEVER_REEXPORTS, COMPONENT_SPREADS];
pub(crate) use components::selector_options;

pub(crate) fn configured(config: &NoMistakesConfig) -> bool {
    RULES.iter().any(|rule| config.rule_configured(rule))
}

pub(crate) fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    configured(config).then(|| GraphBuildPlan {
        never_reexports: config.rule_configured(NEVER_REEXPORTS),
        component_spreads: config.rule_configured(COMPONENT_SPREADS),
        ..GraphBuildPlan::imports_and_workspace()
    })
}

pub(crate) fn check(
    graph: &DepGraph,
    config: &NoMistakesConfig,
    facts: &CheckFactMap,
    rule_id: &str,
) -> Result<AnalysisDiagnostics> {
    let observer = crate::diagnostics::current();
    let modules = exports::Modules {
        graph,
        facts,
        observer: observer.as_deref(),
    };
    let root = graph.root();
    let mut output = AnalysisDiagnostics::default();
    for rule in config.rule_applications(rule_id) {
        let selected = super::selected_rule_files(root, config, rule, facts.graph_file_universe())?;
        let policy = config.effective_rule_analysis(rule)?.unanalyzable;
        let options = (rule_id == COMPONENT_SPREADS)
            .then(|| selector_options(rule))
            .transpose()?;
        let chunks: Vec<_> = selected.par_iter().filter_map(|path| {
            let extension = path.extension().and_then(|extension| extension.to_str());
            let eligible = if options.is_some() {
                matches!(extension, Some("jsx" | "tsx"))
            } else {
                matches!(extension, Some("ts" | "tsx" | "mts" | "cts"))
            };
            if !eligible {
                return None;
            }
            let reporter = Reporter { rule, policy, root, path };
            let mut diagnostics = AnalysisDiagnostics::default();
            if check_file(&modules, &reporter, options.as_ref(), &mut diagnostics).is_none() {
                let message = if facts.ts.get(path).is_some_and(|file| {
                    file.ts.operational_error.is_some() || file.ts.parse_error.is_some()
                }) {
                    "Cannot analyze this source file. Repair its TypeScript or JSX so the rule can follow its module bindings."
                } else {
                    "Cannot analyze this source file. The rule is missing prepared module bindings or source facts."
                };
                reporter.emit(&mut diagnostics, 1, None, message.into());
            }
            Some(diagnostics)
        }).collect();
        for chunk in chunks {
            output.append(chunk);
        }
    }
    Ok(output)
}

fn check_file(
    modules: &exports::Modules<'_>,
    reporter: &Reporter<'_>,
    options: Option<&components::SelectorOptions>,
    output: &mut AnalysisDiagnostics,
) -> Option<()> {
    if let Some(options) = options {
        let (_, jsx) = modules.jsx(reporter.path)?;
        components::check(modules, reporter, options, output, jsx);
    } else {
        let (symbols, _) = modules.types(reporter.path)?;
        never::check(modules, reporter, output, symbols);
    }
    Some(())
}

struct Reporter<'a> {
    rule: &'a RuleDef,
    policy: Unanalyzable,
    root: &'a Path,
    path: &'a Path,
}

impl Reporter<'_> {
    fn emit(
        &self,
        output: &mut AnalysisDiagnostics,
        line: u32,
        target: Option<&str>,
        message: String,
    ) {
        let finding = RuleFinding {
            rule: self.rule.rule.clone(),
            file: relative_slash_path(self.root, self.path),
            line: line as usize,
            message: self.rule.message.clone().unwrap_or(message),
            import: None,
            target: Some(target.unwrap_or("unanalyzable").to_owned()),
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        };
        if target.is_some() {
            output.findings.push(finding);
        } else {
            output.unanalyzable(self.policy, finding);
        }
    }
}
