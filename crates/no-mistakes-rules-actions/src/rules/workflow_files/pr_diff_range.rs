use super::super::host::{ActionsRuleHost, FileSelection};
use super::{gha_kind, parse_yaml, read_workflow_source};
use crate::pr_diff_range::{options, runs, RULE_ID};
use anyhow::Result;
use no_mistakes_rule_kernel::config::analysis_policy::Unanalyzable;
use no_mistakes_rule_kernel::config::rules::RuleDef;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::sort_findings;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
struct Policies {
    shape: Unanalyzable,
    yaml: Unanalyzable,
}

fn policies(host: &impl ActionsRuleHost, rule: &RuleDef, strict: bool) -> Result<Policies> {
    if rule.options.get("unanalyzable").is_some() || host.unanalyzable_override().is_some() {
        let policy = host.effective_rule_analysis(rule)?.unanalyzable;
        return Ok(Policies {
            shape: policy,
            yaml: policy,
        });
    }
    Ok(Policies {
        shape: Unanalyzable::Advise,
        yaml: if strict {
            Unanalyzable::Advise
        } else {
            Unanalyzable::Report
        },
    })
}

pub fn diagnostics_with_files_and_sources(
    host: &impl ActionsRuleHost,
    all_files: &[PathBuf],
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut output = AnalysisDiagnostics::default();
    for rule in host.rule_applications(RULE_ID) {
        let raw_opts: options::Options = rule.strict_rule_options()?;
        let compiled = options::compile(&raw_opts)?;
        let policies = policies(host, rule, compiled.strict_enabled())?;
        let files = host
            .select_rule_files(rule, all_files, FileSelection::default())?
            .files;
        let chunks: Vec<AnalysisDiagnostics> = files
            .par_iter()
            .map(|path| scan_file(host, path, &compiled, defer_suppression, policies))
            .collect();
        for chunk in chunks {
            output.append(chunk);
        }
    }
    sort_findings(&mut output.findings);
    sort_findings(&mut output.advisories);
    Ok(output)
}

fn scan_file(
    host: &impl ActionsRuleHost,
    path: &Path,
    compiled: &options::CompiledOptions,
    defer_suppression: bool,
    policies: Policies,
) -> AnalysisDiagnostics {
    let mut output = AnalysisDiagnostics::default();
    let rel = relative_slash_path(host.root(), path);
    if gha_kind(&rel) != Some(false) {
        return output;
    }
    let content = match read_workflow_source(host, path, RULE_ID) {
        Ok(content) => content,
        Err(finding) => {
            output.unanalyzable(policies.yaml, *finding);
            return output;
        }
    };
    if !defer_suppression && host.has_disable_file_comment(&content, RULE_ID) {
        return output;
    }
    match parse_yaml(host, path, &content, RULE_ID, true) {
        Ok(value) => {
            let (findings, undecidable) = runs::check_parsed(
                &rel,
                content.trim_start_matches('\u{feff}'),
                &value,
                compiled,
            );
            output.findings = findings;
            for finding in undecidable {
                output.unanalyzable(policies.shape, finding);
            }
        }
        Err(finding) => output.unanalyzable(policies.yaml, *finding),
    }
    if !defer_suppression {
        host.suppress_with_source(&mut output.findings, &content);
        host.suppress_with_source(&mut output.advisories, &content);
    }
    output
}

#[cfg(test)]
mod tests;
