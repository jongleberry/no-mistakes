use super::file_diagnostics::finish_diagnostics;
use super::host::ActionsRuleHost;
use super::workflow_files::gha_kind;
use crate::runner_policy::{
    aggregate::aggregate_rule_application,
    options::{compile, validate_options, Options},
    scan::WorkflowScan,
    RULE_ID,
};
use anyhow::Result;
use no_mistakes_rule_kernel::config::rules::RuleDef;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use rayon::prelude::*;
use scan::scan_workflow_with_message;
pub use scope::selector_paths;
use scope::WorkflowApplicationScope;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[cfg(test)]
mod native_path_tests;
mod scan;
mod scope;
#[cfg(test)]
mod tests;
mod workflow_yaml;

pub fn compile_exclude_paths(rule: &RuleDef) -> Result<globset::GlobSet> {
    Ok(compile(rule.strict_rule_options()?)?.exclude_paths)
}

pub fn validate_rule(rule: &RuleDef) -> Result<()> {
    let options: Options = rule.strict_rule_options()?;
    validate_options(&options)
}

pub fn diagnostics_with_files_and_sources(
    host: &impl ActionsRuleHost,
    files: &[PathBuf],
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    Ok(diagnostics_with_coverage(host, files, defer_suppression)?.0)
}

pub fn diagnostics_with_coverage(
    host: &impl ActionsRuleHost,
    files: &[PathBuf],
    defer_suppression: bool,
) -> Result<(AnalysisDiagnostics, bool)> {
    let root = host.root();
    let mut output = AnalysisDiagnostics::default();
    let apps = host.rule_applications(RULE_ID);
    let mut bare_covered = !apps.is_empty();
    for rule in apps {
        let raw: Options = rule.strict_rule_options()?;
        let opts = compile(raw)?;
        let scope = WorkflowApplicationScope::new(host, rule)?;
        let selected = scope.selected_paths(files, &opts);
        let out_of_scope = scope.out_of_scope_selector_workflows(&opts);
        host.guard_workflows(selected.iter().cloned().collect());
        let excluded_workflows = excluded_workflow_names(host, files, &selected);
        let policy = host.effective_rule_analysis(rule)?.unanalyzable;
        let scans: Vec<WorkflowScan> = selected
            .par_iter()
            .map(|path| {
                let rel = relative_slash_path(root, path);
                scan_workflow_with_message(host, path, &rel, &opts, policy, rule.message.as_deref())
            })
            .collect();
        let (app, covered) = aggregate_rule_application(
            scans,
            &opts,
            &excluded_workflows,
            &out_of_scope,
            rule.message.as_deref(),
        );
        if !covered {
            bare_covered = false;
        }
        output.append(app);
    }
    Ok((
        finish_diagnostics(host, output, defer_suppression),
        bare_covered,
    ))
}

fn excluded_workflow_names(
    host: &impl ActionsRuleHost,
    files: &[PathBuf],
    selected: &BTreeSet<PathBuf>,
) -> BTreeSet<String> {
    let root = host.root();
    files
        .iter()
        .filter_map(|path| {
            let rel = relative_slash_path(root, path);
            (host.is_workflow_path(path)
                && gha_kind(&rel) == Some(false)
                && !selected.contains(path))
            .then(|| {
                rel.strip_prefix(".github/workflows/")
                    .unwrap_or(&rel)
                    .to_owned()
            })
        })
        .collect()
}

pub fn workflow_selected(
    host: &impl ActionsRuleHost,
    path: &Path,
    exclude_paths: &globset::GlobSet,
) -> bool {
    let rel = relative_slash_path(host.root(), path);
    host.is_workflow_path(path)
        && gha_kind(&rel) == Some(false)
        && !exclude_paths.is_match(rel.as_str())
}

pub fn workflows_needing_runner_document(
    host: &impl ActionsRuleHost,
    files: &[PathBuf],
) -> Result<BTreeSet<PathBuf>> {
    let mut paths = BTreeSet::new();
    for rule in host.rule_applications(RULE_ID) {
        let opts = compile(rule.strict_rule_options()?)?;
        let scope = WorkflowApplicationScope::new(host, rule)?;
        paths.extend(scope.selected_paths(files, &opts));
    }
    Ok(paths)
}

pub fn guard_selected_workflows(host: &impl ActionsRuleHost, files: &[PathBuf]) {
    for rule in host.rule_applications(RULE_ID) {
        if let Ok(paths) = rule
            .strict_rule_options()
            .and_then(compile)
            .and_then(|opts| {
                WorkflowApplicationScope::new(host, rule)
                    .map(|scope| scope.selected_paths(files, &opts))
            })
        {
            host.guard_workflows(paths.into_iter().collect());
        }
    }
}
