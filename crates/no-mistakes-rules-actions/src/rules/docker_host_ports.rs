use super::file_diagnostics::{application, finish_diagnostics, prefix_diagnostics, sorted};
use super::host::{ActionsRuleHost, FileSelection};
use super::workflow_files::{gha_kind, parse_yaml, read_workflow_source};
use crate::docker_host_ports::{check_parsed_with_workspace, Options, RULE_ID};
use anyhow::Result;
use no_mistakes_rule_kernel::config::analysis_policy::Unanalyzable as UnanalyzablePolicy;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, InputUncertainty};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use rayon::prelude::*;
use std::path::PathBuf;

#[cfg(test)]
mod tests;

pub fn diagnostics_with_files_and_sources(
    host: &impl ActionsRuleHost,
    files: &[PathBuf],
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut diagnostics = AnalysisDiagnostics::default();
    for rule in host.rule_applications(RULE_ID) {
        let options: Options = rule.try_rule_options()?;
        let policy = host.effective_rule_analysis(rule)?.unanalyzable;
        let selected = host
            .select_rule_files(rule, files, FileSelection::default())?
            .files;
        let (mut chunk, input_failures) = scan(host, &selected, &options, policy);
        prefix_diagnostics(rule, &mut chunk);
        diagnostics.append(chunk);
        diagnostics.append(application(
            host,
            rule,
            input_failures,
            defer_suppression,
            InputUncertainty::ReadOrParse,
        )?);
    }
    Ok(sorted(finish_diagnostics(
        host,
        diagnostics,
        defer_suppression,
    )))
}

fn scan(
    host: &impl ActionsRuleHost,
    files: &[PathBuf],
    options: &Options,
    policy: UnanalyzablePolicy,
) -> (AnalysisDiagnostics, Vec<RuleFinding>) {
    let root = host.root();
    let chunks: Vec<_> = files
        .par_iter()
        .filter_map(|path| {
            let rel = relative_slash_path(root, path);
            let action = gha_kind(&rel)?;
            Some(
                read_workflow_source(host, path, RULE_ID).and_then(|source| {
                    parse_yaml(host, path, &source, RULE_ID, true).map(|value| {
                        let source = source.trim_start_matches('\u{feff}');
                        let (findings, unknown) = check_parsed_with_workspace(
                            &rel,
                            source,
                            &value,
                            action,
                            options.require_workspace_user,
                        );
                        (findings, unknown)
                    })
                }),
            )
        })
        .collect();
    let mut diagnostics = AnalysisDiagnostics::default();
    let mut input_failures = Vec::new();
    for chunk in chunks {
        match chunk {
            Ok((findings, unknown)) => {
                diagnostics.findings.extend(findings);
                for finding in unknown {
                    diagnostics.unanalyzable(policy, finding);
                }
            }
            Err(finding) => input_failures.push(*finding),
        }
    }
    (diagnostics, input_failures)
}
