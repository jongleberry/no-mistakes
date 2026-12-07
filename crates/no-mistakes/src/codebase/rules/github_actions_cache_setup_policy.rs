use super::github_actions_workflow_files as workflows;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_actions::cache_setup_policy::{options, scan};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(in crate::codebase::rules) use no_mistakes_rules_actions::cache_setup_policy::validate_options;
pub use no_mistakes_rules_actions::cache_setup_policy::{
    CacheKeyShape, Options, SetupDeadline, RULE_ID,
};

super::diagnostic_source_rule_entrypoints!();

#[doc(hidden)]
pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    use super::file_diagnostics::{application, sorted, InputUncertainty};

    let mut output = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        let options = options::compile(rule.try_rule_options()?)?;
        let (selected, roots) = super::selected_rule_files_with_roots(root, config, rule, files)?;
        let selected = super::matching_files(root, &options.include, &selected, &roots)?;
        let findings = selected
            .par_iter()
            .flat_map_iter(|path| scan_file(root, path, sources, &options))
            .collect();
        output.append(application(
            root,
            sources,
            config,
            rule,
            findings,
            defer_suppression,
            InputUncertainty::ReadOrParse,
        )?);
    }
    Ok(sorted(output))
}

fn scan_file(
    root: &Path,
    path: &Path,
    sources: &SourceStore,
    options: &options::Compiled,
) -> Vec<RuleFinding> {
    let rel = relative_slash_path(root, path);
    let Some(composite_file) = scan::target_kind(&rel, options) else {
        return Vec::new();
    };
    let source = match sources.read_path(path) {
        Ok(source) => source,
        Err(error) => {
            return workflows::unreadable_finding(&error, true, |line| {
                scan::finding(&rel, line, "unanalyzable", "cannot read YAML source")
            })
            .into_iter()
            .collect();
        }
    };
    let value = match sources.parse_yaml_path(path) {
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

#[cfg(test)]
mod tests;
