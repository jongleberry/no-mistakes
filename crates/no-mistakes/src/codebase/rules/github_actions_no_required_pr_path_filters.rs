use super::file_diagnostics::{self, InputUncertainty};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_actions::no_required_pr_path_filters::{
    check_parsed, collect_option_errors, unanalyzable, validate_configured_workflows, Options,
};
use no_mistakes_rules_actions::yaml_document::Document;
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub use no_mistakes_rules_actions::no_required_pr_path_filters::RULE_ID;

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    super::check_sourced_standalone(root, config, check_with_files)
}

super::diagnostic_source_rule_entrypoints!();

pub(crate) fn collect_config_errors(
    root: &Path,
    config_path: Option<&Path>,
    config: &NoMistakesConfig,
    errors: &mut Vec<String>,
) {
    super::validate_options::collect_config_errors(
        root,
        config_path,
        config,
        RULE_ID,
        collect_application_errors,
        errors,
    );
}

pub(super) fn collect_application_errors(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &crate::config::v2::schema::RuleDef,
) -> Result<BTreeSet<String>> {
    let mut app_errors = BTreeSet::new();
    if let Err(error) = super::path_filter::RulePathFilter::new(root, config, rule) {
        app_errors.insert(format!("{error:#}"));
    }
    let options = rule.strict_rule_options::<Options>()?;
    collect_option_errors(&options, &mut app_errors);
    Ok(app_errors)
}

pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut errors = Vec::new();
    collect_config_errors(root, None, config, &mut errors);
    super::validate_options::finish(errors)?;
    let mut output = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        let options: Options = rule.try_rule_options()?;
        let workflows: BTreeSet<String> = options.workflows.into_iter().collect();
        let selected = super::selected_rule_files_matching_with_sources(
            root,
            config,
            rule,
            files,
            sources,
            |path| workflows.contains(&relative_slash_path(root, path)),
        )?;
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
            .flat_map(|path| check_file(&relative_slash_path(root, path), path, sources))
            .collect();
        output.append(file_diagnostics::application(
            root,
            sources,
            config,
            rule,
            findings,
            defer_suppression,
            InputUncertainty::ReadOrParse,
        )?);
    }
    Ok(file_diagnostics::sorted(output))
}

fn check_file(rel: &str, path: &Path, sources: &SourceStore) -> Vec<RuleFinding> {
    let value = match sources.parse_yaml_path(path) {
        Ok(value) => value,
        Err(error) => return vec![unanalyzable(rel, 1, format!("({error})"))],
    };
    let doc = sources
        .read_path(path)
        .ok()
        .and_then(|source| Document::parse(&source));
    check_parsed(rel, &value, doc.as_ref())
}

#[cfg(test)]
#[path = "github_actions_no_required_pr_path_filters/tests.rs"]
mod tests;
