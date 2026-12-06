use super::github_actions_workflow_files::gha_kind;
use super::{selected_rule_files_with_sources, sort_findings, suppress_rule_findings_with_sources};
use crate::codebase::ts_source::{SourceStore, relative_slash_path};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::{file_diagnostics::AnalysisDiagnostics, finding::RuleFinding};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

mod dockerfile;
mod dockerfile_budget;
mod dockerfile_expand;
mod dockerfile_param;
mod dockerfile_walk;
mod options;
mod policy;
mod suppressed_budget;
mod workflow;

pub(in crate::codebase::rules) use options::validate_rule;

pub const RULE_ID: &str = "container-image-policy";

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    super::check_sourced_standalone(&root, config, check_with_files)
}

super::diagnostic_source_rule_entrypoints!();

pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut output = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        let raw: options::Options = rule.strict_rule_options()?;
        let opts = options::compile(raw)?;
        let explicit_dockerfile_globs = rule.options.get("dockerfileGlobs").is_some();
        let selected = selected_rule_files_with_sources(root, config, rule, files, sources)?;
        let unanalyzable = config.effective_rule_analysis(rule)?.unanalyzable;
        let scans: Vec<AnalysisDiagnostics> = selected
            .par_iter()
            .filter_map(|path| {
                let rel = relative_slash_path(root, path);
                if opts.exclude_paths.is_match(rel.as_str()) {
                    return None;
                }
                if gha_kind(&rel).is_some() {
                    Some(workflow::scan_workflow_file_with_custom_message(
                        root,
                        path,
                        &rel,
                        sources,
                        &opts,
                        unanalyzable,
                        rule.message.as_deref(),
                    ))
                } else if (explicit_dockerfile_globs || !rel.ends_with(".dockerignore"))
                    && opts.dockerfile_globs.is_match(rel.as_str())
                {
                    Some(dockerfile::scan_dockerfile_with_custom_message(
                        root,
                        path,
                        &rel,
                        sources,
                        &opts,
                        unanalyzable,
                        rule.message.as_deref(),
                    ))
                } else {
                    None
                }
            })
            .collect();
        let mut app = AnalysisDiagnostics::default();
        for scan in scans {
            app.append(scan);
        }
        if let Some(message) = &rule.message {
            for item in app.findings.iter_mut().chain(&mut app.advisories) {
                if item.message != suppressed_budget::SUPPRESSION_AUDIT_MESSAGE
                    && !item.message.ends_with(dockerfile_budget::BYTE_BUDGET_MESSAGE)
                    && !item.message.ends_with(workflow::YAML_IMAGE_FINDING_BUDGET_MESSAGE)
                    && !item.message.ends_with(workflow::YAML_IMAGE_ADVISORY_BUDGET_MESSAGE)
                    && !item.message.ends_with(workflow::YAML_IMAGE_TRAVERSAL_BUDGET_MESSAGE)
                {
                    item.message.clone_from(message);
                }
            }
        }
        output.append(app);
    }
    if !defer_suppression {
        suppress_rule_findings_with_sources(root, &mut output.findings, sources);
        suppress_rule_findings_with_sources(root, &mut output.advisories, sources);
    }
    sort_findings(&mut output.findings);
    sort_findings(&mut output.advisories);
    Ok(output)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod custom_message_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod expansion_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod grammar_gap_tests;
