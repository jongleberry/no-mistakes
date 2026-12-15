use super::file_diagnostics::{application, sorted};
use super::file_matching::matching_files;
use super::host::{ActionsRuleHost, FileSelection, SelectedRuleFiles};
use super::workflow_files::unreadable_finding;
use crate::cache_setup_policy::{options, scan, RULE_ID};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, InputUncertainty};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

pub fn diagnostics_with_files_and_sources(
    host: &impl ActionsRuleHost,
    files: &[PathBuf],
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let root = host.root();
    let mut output = AnalysisDiagnostics::default();
    for rule in host.rule_applications(RULE_ID) {
        let options = options::compile(rule.try_rule_options()?)?;
        let SelectedRuleFiles {
            files: selected,
            roots,
        } = host.select_rule_files(rule, files, FileSelection::default())?;
        let selected = matching_files(root, &options.include, &selected, &roots)?;
        let findings = selected
            .par_iter()
            .flat_map_iter(|path| scan_file(host, path, &options))
            .collect();
        output.append(application(
            host,
            rule,
            findings,
            defer_suppression,
            InputUncertainty::ReadOrParse,
        )?);
    }
    Ok(sorted(output))
}

fn scan_file(
    host: &impl ActionsRuleHost,
    path: &Path,
    options: &options::Compiled,
) -> Vec<RuleFinding> {
    let rel = relative_slash_path(host.root(), path);
    let Some(composite_file) = scan::target_kind(&rel, options) else {
        return Vec::new();
    };
    let source = match host.read_path(path) {
        Ok(source) => source,
        Err(error) => {
            return unreadable_finding(host, &error, true, |line| {
                scan::finding(&rel, line, "unanalyzable", "cannot read YAML source")
            })
            .into_iter()
            .collect();
        }
    };
    let value = match host.parse_yaml_path(path) {
        Ok(value) => value,
        Err(error) => {
            return vec![scan::finding(
                &rel,
                1,
                "unanalyzable",
                &format!("cannot parse Actions YAML ({error})"),
            )];
        }
    };
    scan::check_parsed(&rel, &source, &value, composite_file, options)
}
