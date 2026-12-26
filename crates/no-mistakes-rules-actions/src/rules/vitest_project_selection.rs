use super::file_diagnostics::{application, prefix_findings, sorted};
use super::host::{ActionsRuleHost, FileSelection};
use super::workflow_files::{gha_kind, scan_yaml_files};
use crate::vitest_project_selection::{check_parsed, options, Options, RULE_ID};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, InputUncertainty};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::suppression::suppress_rule_findings_with_sources;
use std::path::PathBuf;

#[cfg(test)]
mod tests;

pub fn diagnostics_with_files_and_sources(
    host: &impl ActionsRuleHost,
    files: &[PathBuf],
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let root = host.root();
    let mut diagnostics = AnalysisDiagnostics::default();
    for rule in host.rule_applications(RULE_ID) {
        let options: Options = rule.try_rule_options()?;
        let selected = host
            .select_rule_files(rule, files, FileSelection::default())?
            .files;
        let compiled = options::compile(&options)?;
        let (mut findings, input_failures) = scan(host, &compiled, &selected);
        if !defer_suppression {
            suppress_rule_findings_with_sources(root, &mut findings, host);
        }
        prefix_findings(rule, &mut findings);
        diagnostics.findings.extend(findings);
        diagnostics.append(application(
            host,
            rule,
            input_failures,
            defer_suppression,
            InputUncertainty::ReadOrParse,
        )?);
    }
    Ok(sorted(diagnostics))
}

fn scan(
    host: &impl ActionsRuleHost,
    compiled: &options::Compiled,
    files: &[PathBuf],
) -> (Vec<RuleFinding>, Vec<RuleFinding>) {
    if compiled.projects.is_empty() {
        return (Vec::new(), Vec::new());
    }
    scan_yaml_files(
        host,
        files,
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
