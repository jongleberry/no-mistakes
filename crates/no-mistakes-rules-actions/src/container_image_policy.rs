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
    let root = sources.root();
    let mut output = AnalysisDiagnostics::default();
    for rule in sources.rule_applications(RULE_ID) {
        let raw: options::Options = rule.strict_rule_options()?;
        let opts = options::compile(raw)?;
        let explicit_dockerfile_globs = rule.options.get("dockerfileGlobs").is_some();
        let selected = sources
            .select_rule_files(rule, files, FileSelection::with_sources())?
            .files;
        let unanalyzable = sources.effective_rule_analysis(rule)?.unanalyzable;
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
