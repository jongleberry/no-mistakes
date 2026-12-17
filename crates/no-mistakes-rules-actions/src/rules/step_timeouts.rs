use super::file_matching::FileMatcher;
use super::host::{ActionsRuleHost, FileSelection, SelectedRuleFiles};
use crate::step_timeouts::{
    compile_options, selector_file, yaml::finding, CompiledOptions, Options, DEFAULT_INCLUDE,
    RULE_ID,
};
use anyhow::Result;
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::config::analysis_policy::Unanalyzable;
use no_mistakes_rule_kernel::config::rules::RuleDef;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::sort_findings;
use no_mistakes_rule_kernel::paths::{normalize_path, relative_slash_path};
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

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
        let entries: Vec<(String, String)> = raw
            .allow
            .iter()
            .map(|entry| {
                let file = selector_file(&entry.step)
                    .filter(|file| {
                        let path = RepoPath::resolve_native_path(root, Path::new(file));
                        matcher.is_match(&normalize_path(&path))
                    })
                    .unwrap_or_default()
                    .to_string();
                (file, entry.step.clone())
            })
            .collect();
        let missing = host.missing_file_findings(rule, "allow", &entries);
        let unanalyzable = resolve_unanalyzable(host, rule)?;
        let compiled = compile_options(raw, unanalyzable, defer_suppression)?;
        let files = matcher.select(&selected);
        let mut chunk = scan_files(host, &compiled, &files);
        chunk.findings.extend(missing);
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
