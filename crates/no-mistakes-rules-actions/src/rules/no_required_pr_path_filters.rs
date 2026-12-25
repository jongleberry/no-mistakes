use super::file_diagnostics::{application, sorted};
use super::host::{ActionsRuleHost, FileSelection};
use crate::no_required_pr_path_filters::{
    check_parsed, collect_option_errors, unanalyzable, validate_configured_workflows, Options,
    RULE_ID,
};
use crate::yaml_document::Document;
use anyhow::Result;
use no_mistakes_rule_kernel::config::rules::RuleDef;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, InputUncertainty};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::reread_source;
use no_mistakes_rule_kernel::validate_options::finish;
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

pub fn collect_config_errors(
    host: &impl ActionsRuleHost,
    config_path: Option<&Path>,
    errors: &mut Vec<String>,
) {
    super::file_diagnostics::collect_config_errors(
        host,
        config_path,
        RULE_ID,
        &|rule| collect_application_errors(host, rule),
        errors,
    );
}

pub fn collect_application_errors(
    host: &impl ActionsRuleHost,
    rule: &RuleDef,
) -> Result<BTreeSet<String>> {
    super::file_diagnostics::collect_filter_and_option_errors(host, rule, collect_option_errors)
}

pub fn diagnostics_with_files_and_sources(
    host: &impl ActionsRuleHost,
    files: &[PathBuf],
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut errors = Vec::new();
    collect_config_errors(host, None, &mut errors);
    finish(errors)?;
    let root = host.root();
    let mut output = AnalysisDiagnostics::default();
    for rule in host.rule_applications(RULE_ID) {
        let options: Options = rule.try_rule_options()?;
        let workflows: BTreeSet<String> = options.workflows.into_iter().collect();
        let selected = host
            .select_rule_files(
                rule,
                files,
                FileSelection::with_sources()
                    .matching(&|path| workflows.contains(&relative_slash_path(root, path))),
            )?
            .files;
        let present_paths: BTreeSet<String> = files
            .iter()
            .map(|path| relative_slash_path(root, path))
            .filter(|rel| workflows.contains(rel))
            .collect();
        let selected_paths: BTreeSet<String> = selected
            .iter()
            .map(|path| relative_slash_path(root, path))
            .collect();
        validate_configured_workflows(&workflows, &present_paths, &selected_paths)?;
        let findings = selected
            .par_iter()
            .flat_map(|path| check_file(host, &relative_slash_path(root, path), path))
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

fn check_file(host: &impl ActionsRuleHost, rel: &str, path: &Path) -> Vec<RuleFinding> {
    let value = match host.parse_yaml_path(path) {
        Ok(value) => value,
        Err(error) => {
            let fix = "Repair the workflow YAML and run the check again";
            return vec![unanalyzable(rel, 1, format!("({error})"), fix)];
        }
    };
    let doc = reread_source(host, path).and_then(|source| Document::parse(&source));
    check_parsed(rel, &value, doc.as_ref())
}
