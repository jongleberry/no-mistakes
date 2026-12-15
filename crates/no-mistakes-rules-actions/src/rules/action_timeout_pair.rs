use super::file_diagnostics::{self, sorted};
use super::file_matching::matching_files;
use super::host::ActionsRuleHost;
use crate::action_timeout_pair::{compile_options, CompiledOptions, Options, RULE_ID};
use anyhow::Result;
use no_mistakes_rule_kernel::config::rules::RuleDef;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, InputUncertainty};
use no_mistakes_rule_kernel::validate_options::{includes, nonblank, option};
use std::path::PathBuf;

mod scan;

#[cfg(test)]
mod tests;

pub fn validate_rule(rule: &RuleDef) -> Result<()> {
    let options: Options = rule.strict_rule_options()?;
    includes(&rule.rule, &options.include)?;
    for (index, value) in options.uses.iter().enumerate() {
        nonblank(&rule.rule, option("uses").index(index), value)?;
    }
    if options.nested_timeout_seconds.is_some() || options.nested_below_step_timeout {
        nonblank(&rule.rule, option("nestedInput"), &options.nested_input)?;
    }
    Ok(())
}

pub fn diagnostics_with_files_and_sources(
    host: &impl ActionsRuleHost,
    all_files: &[PathBuf],
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let root = host.root();
    let mut diagnostics = AnalysisDiagnostics::default();
    for rule in host.rule_applications(RULE_ID) {
        let mut opts = compile_options(rule.try_rule_options()?);
        if opts.uses.is_empty() {
            continue;
        }
        if opts.nested_below_step_timeout {
            opts.unanalyzable = host.effective_rule_analysis(rule)?.unanalyzable;
        }
        opts.target_roots = host.target_roots(rule);
        let files: Vec<PathBuf> = all_files
            .iter()
            .filter(|path| host.allowed_by_roots_and_skip(path, &opts.target_roots))
            .cloned()
            .collect();
        let files = host.filter_rule_files(rule, &files)?;
        if files.is_empty() {
            continue;
        }
        let files = matching_files(root, &opts.include, &files, &opts.target_roots)?;
        let (mut application, input_failures) =
            scan::scan_files(host, &opts, &files, defer_suppression);
        if let Some(message) = rule
            .message
            .as_ref()
            .filter(|_| opts.nested_below_step_timeout)
        {
            for finding in application
                .findings
                .iter_mut()
                .chain(&mut application.advisories)
            {
                finding.message.clone_from(message);
            }
        }
        diagnostics.append(application);
        diagnostics.append(file_diagnostics::application(
            host,
            rule,
            input_failures,
            defer_suppression,
            InputUncertainty::ReadOrParse,
        )?);
    }
    Ok(sorted(diagnostics))
}
