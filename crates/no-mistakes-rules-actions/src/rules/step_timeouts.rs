use super::file_matching::FileMatcher;
use super::host::{ActionsRuleHost, FileSelection, SelectedRuleFiles};
use crate::step_timeouts::{
    compile_options, selector_file, yaml::finding, CompiledOptions, Options, DEFAULT_INCLUDE,
    RULE_ID,
};
use anyhow::Result;
use no_mistakes_rule_kernel::config::analysis_policy::Unanalyzable;
use no_mistakes_rule_kernel::config::rules::RuleDef;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::sort_findings;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

mod scan;
#[cfg(test)]
mod tests;
pub mod validation;

pub fn diagnostics_with_files_and_sources(
    host: &impl ActionsRuleHost,
    all_files: &[PathBuf],
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let root = host.root();
    let mut output = AnalysisDiagnostics::default();
    for rule in host.rule_applications(RULE_ID) {
        let raw: Options = rule.try_rule_options()?;
        let SelectedRuleFiles {
            files: selected,
            roots,
        } = host.select_rule_files(rule, all_files, FileSelection::with_sources())?;
        let defaults = raw.include.is_empty();
        let matcher = FileMatcher::new(
            root,
            &roots,
            raw.include
                .iter()
                .map(String::as_str)
                .chain(DEFAULT_INCLUDE.iter().copied().filter(|_| defaults)),
        )?;
        let selectors = raw
            .allow
            .iter()
            .map(|entry| entry.step.clone())
            .collect::<Vec<_>>();
        let unanalyzable = resolve_unanalyzable(host, rule)?;
        let compiled = compile_options(raw, unanalyzable, defer_suppression)?;
        let files = matcher.select(&selected);
        let mut chunk = scan_files(host, &compiled, &files);
        // A file-level disable means the rule never runs in that file, so it
        // is not evidence: the file must be inconclusive for the stale-entry
        // audit rather than counted as checked.
        let checked = files
            .iter()
            .filter(|path| !host.file_disabled(path, RULE_ID))
            .map(|path| relative_slash_path(root, path))
            .collect::<BTreeSet<_>>();
        let complete = !compiled.analysis_incomplete.load(Ordering::Relaxed);
        chunk.findings.extend(host.finish_unused_allow_audit(
            rule,
            "allow",
            &selectors,
            &compiled.usage,
            &|index| {
                complete
                    && selector_file(&selectors[index]).is_some_and(|file| checked.contains(file))
            },
            &|index| {
                selector_file(&selectors[index])
                    .filter(|file| matcher.is_match_repo_relative(file))
                    .unwrap_or_default()
                    .to_string()
            },
        ));
        output.append(chunk);
    }
    sort_findings(&mut output.findings);
    sort_findings(&mut output.advisories);
    Ok(output)
}

fn scan_files(
    host: &impl ActionsRuleHost,
    opts: &CompiledOptions,
    files: &[PathBuf],
) -> AnalysisDiagnostics {
    let root = host.root();
    let chunks: Vec<_> = files
        .par_iter()
        .map(|path| scan::check_file(host, path, opts))
        .collect();
    let mut output = AnalysisDiagnostics::default();
    for chunk in chunks {
        output.append(chunk);
    }
    let present: BTreeSet<_> = files
        .iter()
        .map(|path| relative_slash_path(root, path))
        .collect();
    for key in opts.allow.keys() {
        if selector_file(key).is_none() {
            output.findings.push(finding(
                key,
                1,
                format!("{key}: malformed {RULE_ID} allow selector; expected file#job#step"),
                Some(key),
            ));
        }
    }
    for key in &opts.duplicate_allow {
        let Some(path) = selector_file(key) else {
            continue;
        };
        if !present.contains(path) {
            output.findings.push(finding(
                path,
                1,
                format!("{path}: duplicate {RULE_ID} allow entry `{key}`"),
                Some(key),
            ));
        }
    }
    output
}

fn resolve_unanalyzable(host: &impl ActionsRuleHost, rule: &RuleDef) -> Result<Unanalyzable> {
    if rule.options.get("unanalyzable").is_some() || host.unanalyzable_override().is_some() {
        Ok(host.effective_rule_analysis(rule)?.unanalyzable)
    } else {
        Ok(Unanalyzable::Advise)
    }
}
