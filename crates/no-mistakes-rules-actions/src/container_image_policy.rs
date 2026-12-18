use crate::rules::{
    host::{ActionsRuleHost, FileSelection},
    workflow_files::gha_kind,
};
use anyhow::Result;
use no_mistakes_rule_kernel::{
    file_diagnostics::AnalysisDiagnostics, finding::sort_findings, paths::relative_slash_path,
    suppression::suppress_rule_findings_with_sources,
};
use rayon::prelude::*;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

mod dockerfile_document;
pub use dockerfile_document::DockerfileDocument;

pub trait ContainerHost: ActionsRuleHost {
    fn dockerfile_document(&self, path: &Path, source: Arc<str>) -> Arc<DockerfileDocument>;
}

mod dockerfile;
mod dockerfile_budget;
mod dockerfile_expand;
mod dockerfile_param;
mod dockerfile_walk;
mod options;
mod policy;
mod suppressed_budget;
mod workflow;

pub use options::validate_rule;

pub const RULE_ID: &str = "container-image-policy";

pub fn evaluate(
    sources: &impl ContainerHost,
    files: &[PathBuf],
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut output = AnalysisDiagnostics::default();
    for rule in sources.rule_applications(RULE_ID) {
        output.append(evaluate_application(sources, rule, files, None, None)?);
    }
    finish_output(sources, &mut output, defer_suppression);
    Ok(output)
}

/// Evaluate one rule application, optionally tracking allowed-expression usage
/// and reporting every scanned file through `checked` for the staleness audit.
pub fn evaluate_application(
    sources: &impl ContainerHost,
    rule: &no_mistakes_rule_kernel::config::rules::RuleDef,
    files: &[PathBuf],
    usage: Option<&no_mistakes_rule_kernel::allow_usage::AllowUsage>,
    checked: Option<&(dyn Fn(&Path) + Sync)>,
) -> Result<AnalysisDiagnostics> {
    let root = sources.root();
    let raw: options::Options = rule.strict_rule_options()?;
    let opts = options::compile(raw)?;
    let explicit_dockerfile_globs = rule.options.get("dockerfileGlobs").is_some();
    let selected = sources
        .select_rule_files(rule, files, FileSelection::with_sources())?
        .files;
    let unanalyzable = sources.effective_rule_analysis(rule)?.unanalyzable;
    let scans: Vec<(&PathBuf, AnalysisDiagnostics, bool)> = selected
        .par_iter()
        .filter_map(|path| {
            let rel = relative_slash_path(root, path);
            if !opts.scans_file(&rel, explicit_dockerfile_globs) {
                return None;
            }
            let audit = no_mistakes_rule_kernel::allow_usage::AuditContext::new(
                unanalyzable,
                rule.message.as_deref(),
                usage,
            );
            let (diagnostics, complete) = if gha_kind(&rel).is_some() {
                workflow::scan_workflow_file_with_custom_message(
                    root, path, &rel, sources, &opts, audit,
                )
            } else {
                dockerfile::scan_dockerfile_with_custom_message(
                    root, path, &rel, sources, &opts, audit,
                )
            };
            Some((path, diagnostics, complete))
        })
        .collect();
    let mut app = AnalysisDiagnostics::default();
    for (path, scan, complete) in scans {
        if complete {
            if let Some(checked) = checked {
                checked(path);
            }
        }
        app.append(scan);
    }
    if let Some(message) = &rule.message {
        for item in app.findings.iter_mut().chain(&mut app.advisories) {
            if item.message != suppressed_budget::SUPPRESSION_AUDIT_MESSAGE
                && !item
                    .message
                    .ends_with(dockerfile_budget::BYTE_BUDGET_MESSAGE)
                && !item
                    .message
                    .ends_with(workflow::YAML_IMAGE_FINDING_BUDGET_MESSAGE)
                && !item
                    .message
                    .ends_with(workflow::YAML_IMAGE_ADVISORY_BUDGET_MESSAGE)
                && !item
                    .message
                    .ends_with(workflow::YAML_IMAGE_TRAVERSAL_BUDGET_MESSAGE)
            {
                item.message.clone_from(message);
            }
        }
    }
    Ok(app)
}

fn finish_output(
    sources: &impl ContainerHost,
    output: &mut AnalysisDiagnostics,
    defer_suppression: bool,
) {
    if !defer_suppression {
        let root = sources.root();
        suppress_rule_findings_with_sources(root, &mut output.findings, sources);
        suppress_rule_findings_with_sources(root, &mut output.advisories, sources);
    }
    sort_findings(&mut output.findings);
    sort_findings(&mut output.advisories);
}

pub use options::{compile as compile_options, Options};
#[cfg(test)]
mod tests;

#[cfg(test)]
mod custom_message_tests;

#[cfg(test)]
mod expansion_tests;

#[cfg(test)]
mod grammar_gap_tests;

#[cfg(test)]
mod aliases_tests;

#[cfg(test)]
mod modifiers_tests;

#[cfg(test)]
mod operators_tests;

#[cfg(test)]
mod parsing_tests;

#[cfg(test)]
mod quoted_tests;

#[cfg(test)]
mod recovery_tests;
