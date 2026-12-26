use super::super::file_diagnostics::{self, sorted};
use super::super::host::{ActionsRuleHost, FileSelection};
use super::{gha_kind, scan_yaml_files};
use crate::no_poll_wait_job::{check_parsed, compile, Options, RULE_ID};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, InputUncertainty};
use no_mistakes_rule_kernel::suppression::suppress_rule_findings_with_sources;
use std::path::PathBuf;

pub fn diagnostics_with_files_and_sources(
    host: &impl ActionsRuleHost,
    all_files: &[PathBuf],
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut output = AnalysisDiagnostics::default();
    for rule in host.rule_applications(RULE_ID) {
        let opts: Options = rule.try_rule_options()?;
        let files = host
            .select_rule_files(rule, all_files, FileSelection::default())?
            .files;
        let polls = compile(&opts)?;
        let (mut findings, failures) = scan_yaml_files(
            host,
            &files,
            RULE_ID,
            &gha_kind,
            &|rel, source, value, action| {
                check_parsed(rel, source, value, action, &polls, opts.ignore_for_loops)
            },
        );
        if !defer_suppression {
            suppress_rule_findings_with_sources(host.root(), &mut findings, host);
        }
        file_diagnostics::prefix_findings(rule, &mut findings);
        output.findings.extend(findings);
        output.append(file_diagnostics::application(
            host,
            rule,
            failures,
            defer_suppression,
            InputUncertainty::ReadOrParse,
        )?);
    }
    Ok(sorted(output))
}

#[cfg(test)]
mod tests;
