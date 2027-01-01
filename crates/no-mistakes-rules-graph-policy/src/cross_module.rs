use anyhow::Result;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::DepGraph;
use no_mistakes_core::codebase::rules::analysis_policy::AnalysisDiagnostics;
use no_mistakes_core::codebase::rules::RuleFinding;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig, Unanalyzable};
use rayon::prelude::*;
use std::path::Path;

mod components;
mod exports;
mod never;

#[cfg(test)]
mod tests;

pub use components::RULE_ID as COMPONENT_SPREADS;
pub use never::RULE_ID as NEVER_REEXPORTS;
pub const RULES: [&str; 2] = [NEVER_REEXPORTS, COMPONENT_SPREADS];
pub(crate) use components::selector_options;

pub fn validate_component_spreads(rule: &RuleDef) -> Result<()> {
    selector_options(rule).map(drop)
}

pub fn check(
    graph: &DepGraph,
    config: &NoMistakesConfig,
    facts: &CheckFactMap,
    rule_id: &str,
) -> Result<AnalysisDiagnostics> {
    let observer = no_mistakes_core::diagnostics::current();
    let modules = exports::Modules {
        graph,
        facts,
        observer: observer.as_deref(),
    };
    let root = graph.root();
    let mut output = AnalysisDiagnostics::default();
    for rule in config.rule_applications(rule_id) {
        let selected = no_mistakes_core::codebase::rules::selected_rule_files(
            root,
            config,
            rule,
            facts.graph_file_universe(),
        )?;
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
            message: self.rule.with_message(message),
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
