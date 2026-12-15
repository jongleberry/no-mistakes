use super::file_diagnostics::{application, sorted};
use super::host::{ActionsRuleHost, FileSelection};
use crate::no_insta_snapshot_updates::{check_workflow, is_workflow_file, RULE_ID};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, InputUncertainty};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::checked_source;
use rayon::prelude::*;
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Options {}

pub fn diagnostics_with_files_and_sources(
    host: &impl ActionsRuleHost,
    all_files: &[PathBuf],
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut output = AnalysisDiagnostics::default();
    for rule in host.rule_applications(RULE_ID) {
        let _opts: Options = rule.try_rule_options()?;
        let files = host
            .select_rule_files(rule, all_files, FileSelection::default())?
            .files;
        let findings: Vec<RuleFinding> = files
            .par_iter()
            .flat_map(|path| scan_workflow(host, path))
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

fn scan_workflow(host: &impl ActionsRuleHost, path: &Path) -> Vec<RuleFinding> {
    let root = host.root();
    let relative = relative_slash_path(root, path);
    if !is_workflow_file(&relative) {
        return Vec::new();
    }
    let source = match checked_source(host, path, root, RULE_ID) {
        Ok(source) => source,
        Err(finding) => return vec![*finding],
    };
    match host.parse_yaml_path(path) {
        Ok(yaml) => check_workflow(&relative, &source, &yaml),
        Err(err) => vec![finding(
            &relative,
            err.line,
            "unanalyzable",
            format!(
                "workflow YAML could not be parsed ({err}), so `INSTA_UPDATE` settings cannot be checked statically. Fix the YAML syntax or suppress this file."
            ),
        )],
    }
}

fn finding(relative: &str, line: usize, target: &str, message: String) -> RuleFinding {
    RuleFinding {
        rule: RULE_ID.into(),
        file: relative.into(),
        line,
        message,
        import: None,
        target: Some(target.into()),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}
