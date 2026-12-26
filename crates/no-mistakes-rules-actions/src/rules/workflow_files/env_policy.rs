use super::super::file_diagnostics::{self, sorted};
use super::super::file_matching::{configured_includes, matching_files};
use super::super::host::{ActionsRuleHost, FileSelection};
use crate::env_policy::{compile, Options, Policy, RULE_ID};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, InputUncertainty};
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::path::PathBuf;

mod scan;

const DEFAULT_INCLUDE: &[&str] = &[
    ".github/workflows/**/*.yml",
    ".github/workflows/**/*.yaml",
    ".github/actions/**/action.yml",
    ".github/actions/**/action.yaml",
];

pub fn diagnostics_with_files_and_sources(
    host: &impl ActionsRuleHost,
    all_files: &[PathBuf],
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let root = host.root();
    let mut output = AnalysisDiagnostics::default();
    for rule in host.rule_applications(RULE_ID) {
        let opts: Options = rule.try_rule_options()?;
        let policy = compile(&opts)?;
        let unanalyzable = host.effective_rule_analysis(rule)?.unanalyzable;
        if policy.required.is_empty() && policy.forbidden.is_empty() && policy.unused.is_none() {
            continue;
        }
        let selected = host.select_rule_files(rule, all_files, FileSelection::default())?;
        let include = configured_includes(opts.include, DEFAULT_INCLUDE);
        let files = matching_files(root, &include, &selected.files, &selected.roots)?;
        let tracked: BTreeSet<_> = host
            .tracked_analysis_paths_for(&selected.roots)
            .iter()
            .flat_map(|paths| paths.iter())
            .map(|path| no_mistakes_rule_kernel::paths::relative_slash_path(root, path))
            .collect();
        let chunks: Vec<_> = files
            .par_iter()
            .map(|path| {
                scan::check_file(
                    host,
                    path,
                    &policy,
                    defer_suppression,
                    unanalyzable,
                    &tracked,
                )
            })
            .collect();
        let mut input_failures = Vec::new();
        for chunk in chunks {
            match chunk {
                Ok(mut diagnostics) => {
                    file_diagnostics::prefix_diagnostics(rule, &mut diagnostics);
                    output.append(diagnostics);
                }
                Err(finding) => input_failures.push(*finding),
            }
        }
        output.append(file_diagnostics::application(
            host,
            rule,
            input_failures,
            defer_suppression,
            InputUncertainty::ReadOrParse,
        )?);
    }
    Ok(sorted(output))
}

#[cfg(test)]
mod tests;
