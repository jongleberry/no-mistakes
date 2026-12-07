use crate::codebase::rules::file_diagnostics::{self, InputUncertainty};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_actions::download_integrity::gha_kind;
use no_mistakes_rules_actions::vitest_project_selection::check_parsed;
use std::path::{Path, PathBuf};

pub(in crate::codebase::rules) use no_mistakes_rules_actions::vitest_project_selection::options;
pub use no_mistakes_rules_actions::vitest_project_selection::{Options, RULE_ID};

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    super::check_sourced_standalone(root, config, check_with_files)
}

super::diagnostic_source_rule_entrypoints!();

pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut diagnostics = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        let options: Options = rule.try_rule_options()?;
        let selected = super::selected_rule_files(root, config, rule, files)?;
        let compiled = options::compile(&options)?;
        let (mut findings, input_failures) = scan(root, &compiled, &selected, sources);
        if !defer_suppression {
            super::suppress_rule_findings_with_sources(root, &mut findings, sources);
        }
        diagnostics.findings.extend(findings);
        diagnostics.append(file_diagnostics::application(
            root,
            sources,
            config,
            rule,
            input_failures,
            defer_suppression,
            InputUncertainty::ReadOrParse,
        )?);
    }
    Ok(file_diagnostics::sorted(diagnostics))
}

fn scan(
    root: &Path,
    compiled: &options::Compiled,
    files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
) -> (Vec<RuleFinding>, Vec<RuleFinding>) {
    if compiled.projects.is_empty() {
        return (Vec::new(), Vec::new());
    }
    super::github_actions_workflow_files::scan_yaml_files(
        root,
        files,
        sources,
        RULE_ID,
        &|rel| {
            let action = gha_kind(rel)?;
            compiled
                .projects
                .iter()
                .any(|policy| policy.workflows.is_match(rel))
                .then_some(action)
        },
        &|rel, content, value, action| check_parsed(rel, content, value, action, compiled),
    )
}

#[cfg(test)]
mod tests;
