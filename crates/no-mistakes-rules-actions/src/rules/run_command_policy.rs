use super::file_diagnostics::finish_diagnostics;
use super::file_matching::matching_files;
use super::host::{ActionsRuleHost, FileSelection, SelectedRuleFiles};
use super::workflow_files::{gha_kind, unreadable_finding};
use crate::run_command_policy::{
    options::{self, CompiledOptions, Options},
    runs, RULE_ID,
};
use anyhow::Result;
use no_mistakes_rule_kernel::config::analysis_policy::Unanalyzable;
use no_mistakes_rule_kernel::config::rules::RuleDef;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::{input_failure, unanalyzable_source};
use rayon::prelude::*;
use serde_yaml::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[cfg(test)]
mod tests;

enum ScanTarget<'a> {
    Workflow(&'a Path, bool),
    Shell(&'a Path),
}

pub fn diagnostics_with_files_and_sources(
    host: &impl ActionsRuleHost,
    files: &[PathBuf],
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let root = host.root();
    let mut output = AnalysisDiagnostics::default();
    for rule in host.rule_applications(RULE_ID) {
        let options: Options = rule.try_rule_options()?;
        let compiled = options::compile(options)?;
        let SelectedRuleFiles {
            files: selected,
            roots,
        } = host.select_rule_files(rule, files, FileSelection::default())?;
        let unanalyzable = resolve_unanalyzable(host, rule)?;
        if !compiled.has_checks() {
            continue;
        }
        let workflow_files = if compiled.include.is_empty() {
            selected.clone()
        } else {
            matching_files(root, &compiled.include, &selected, &roots)?
        };
        let shell_files = if compiled.shell_files.is_empty() {
            Vec::new()
        } else {
            matching_files(root, &compiled.shell_files, &selected, &roots)?
        };
        let targets = collect_targets(root, &workflow_files, &shell_files);
        let chunks: Vec<_> = targets
            .par_iter()
            .map(|target| {
                scan_target(
                    host,
                    target,
                    &compiled,
                    unanalyzable,
                    rule.message.as_deref(),
                )
            })
            .collect();
        for chunk in chunks {
            output.append(chunk);
        }
    }
    Ok(finish_diagnostics(host, output, defer_suppression))
}

fn collect_targets<'a>(
    root: &Path,
    workflow_files: &'a [PathBuf],
    shell_files: &'a [PathBuf],
) -> Vec<ScanTarget<'a>> {
    let mut targets = Vec::new();
    for path in workflow_files {
        let rel = relative_slash_path(root, path);
        if let Some(action) = gha_kind(&rel) {
            targets.push(ScanTarget::Workflow(path, action));
        }
    }
    for path in shell_files {
        let rel = relative_slash_path(root, path);
        if gha_kind(&rel).is_none() {
            targets.push(ScanTarget::Shell(path));
        }
    }
    targets
}

fn scan_target(
    host: &impl ActionsRuleHost,
    target: &ScanTarget<'_>,
    compiled: &CompiledOptions,
    unanalyzable: Unanalyzable,
    message: Option<&str>,
) -> AnalysisDiagnostics {
    let root = host.root();
    let result = match target {
        ScanTarget::Workflow(path, action) => {
            let rel = relative_slash_path(root, path);
            load_file(host, path).map(|(source, value)| {
                runs::check_parsed(
                    &rel,
                    source.trim_start_matches('\u{feff}'),
                    *action,
                    &value,
                    compiled,
                    unanalyzable,
                    message,
                )
            })
        }
        ScanTarget::Shell(path) => {
            let rel = relative_slash_path(root, path);
            read_source(host, path).map(|source| {
                runs::check_shell_source(&rel, &source, compiled, unanalyzable, message)
            })
        }
    };
    match result {
        Ok(diagnostics) => diagnostics,
        Err(mut finding) => {
            finding.message = no_mistakes_rule_kernel::config::rules::entry_message::with_message(
                message,
                finding.message,
            );
            let mut diagnostics = AnalysisDiagnostics::default();
            diagnostics.unanalyzable(unanalyzable, *finding);
            diagnostics
        }
    }
}

fn read_source(host: &impl ActionsRuleHost, path: &Path) -> Result<Arc<str>, Box<RuleFinding>> {
    let root = host.root();
    host.read_source_path(path).map_err(|error| {
        Box::new(no_mistakes_rule_kernel::source_access::read_failure(
            root, path, RULE_ID, &error,
        ))
    })
}

fn load_file(
    host: &impl ActionsRuleHost,
    path: &Path,
) -> Result<(Arc<str>, Arc<Value>), Box<RuleFinding>> {
    let root = host.root();
    let source = match host.read_path(path) {
        Ok(source) => source,
        Err(error) => {
            if let Some(finding) = unreadable_finding(host, &error, false, |line| {
                let mut item = no_mistakes_rule_kernel::source_access::read_failure(
                    root, path, RULE_ID, &error,
                );
                item.line = line;
                item
            }) {
                return Err(Box::new(finding));
            }
            return Err(Box::new(input_failure(
                root,
                path,
                RULE_ID,
                "source could not be read",
                "restore read access",
            )));
        }
    };
    let value = host
        .parse_loaded_yaml(path, &source, true)
        .map_err(|error| {
            let mut finding = unanalyzable_source(
                root,
                path,
                RULE_ID,
                format_args!("YAML could not be parsed ({error})"),
            );
            finding.line = error.line;
            Box::new(finding)
        })?;
    Ok((source, value))
}

fn resolve_unanalyzable(host: &impl ActionsRuleHost, rule: &RuleDef) -> Result<Unanalyzable> {
    if rule.options.get("unanalyzable").is_some() || host.unanalyzable_override().is_some() {
        Ok(host.effective_rule_analysis(rule)?.unanalyzable)
    } else {
        Ok(Unanalyzable::Advise)
    }
}
