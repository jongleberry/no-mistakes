//! Docker image references in workflow `run:` shell scripts.

mod action_builds;
mod built;
mod docker;
mod env;
mod judge;
mod shell_env;
mod target_env;
mod wrapper_env;

use super::super::options::CompiledOptions;
use super::super::policy::canonicalize_image;
use crate::script_expressions::step_run_lines;
use crate::shell_commands::{run_step_occurrences, RunStep};
use crate::yaml_document::Document;
use action_builds::ActionBuild;
use no_mistakes_rule_kernel::allow_usage::AuditContext;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::collections::BTreeMap;

enum Event {
    Run(RunStep),
    Build(ActionBuild),
}

impl Event {
    fn step(&self) -> usize {
        match self {
            Self::Run(step) => step.step,
            Self::Build(build) => build.step,
        }
    }
}

/// Docker uses `latest` when a reference has no tag, so local-image identity
/// normalizes that spelling in addition to the registry and namespace.
pub(super) fn local_image_key(image: &str) -> String {
    let canonical = canonicalize_image(image);
    if canonical.contains('@') {
        return canonical;
    }
    let name = canonical.rsplit('/').next().unwrap_or(&canonical);
    if name.contains(':') {
        canonical
    } else {
        format!("{canonical}:latest")
    }
}

pub(super) fn step_definitely_runs(document: &Document, step_node: usize) -> bool {
    document.field(step_node, "if").is_none()
}

pub(super) struct ScanInput<'a> {
    pub document: &'a Document,
    pub source: &'a str,
    pub rel: &'a str,
    pub opts: &'a CompiledOptions,
    pub audit: AuditContext<'a>,
}

pub(super) fn scan_document_runs(
    input: ScanInput<'_>,
    start_root: usize,
    action: bool,
    diagnostics: &mut AnalysisDiagnostics,
) -> bool {
    let document = input.document;
    let mut groups: BTreeMap<(usize, String), Vec<Event>> = BTreeMap::new();
    for step in run_step_occurrences(document, input.source, start_root) {
        groups
            .entry((step.root, step.job.clone()))
            .or_default()
            .push(Event::Run(step));
    }
    for build in action_builds::collect(document, start_root) {
        groups
            .entry((build.root, build.job.clone()))
            .or_default()
            .push(Event::Build(build));
    }
    let located = step_run_lines(input.source, action);
    let judge_context = judge::ScanContext {
        document,
        located: &located,
        rel: input.rel,
        opts: input.opts,
        audit: input.audit,
    };
    let mut complete = true;
    for (_, mut events) in groups {
        events.sort_by_key(Event::step);
        let mut built = built::BuiltImages::default();
        for event in events {
            match event {
                Event::Build(action_build) => {
                    let target_env = env::literal_env_parts(
                        document,
                        action_build.root,
                        action_build.job_node,
                        action_build.step_node,
                    );
                    let target = docker::target_from_environment(&target_env);
                    let certainty = if step_definitely_runs(document, action_build.step_node) {
                        built::BuildCertainty::Certain
                    } else {
                        built::BuildCertainty::Uncertain
                    };
                    for tag in &action_build.tags {
                        if let Some(key) = docker::built_image_key(&target, tag) {
                            built.insert(key, certainty);
                        }
                    }
                }
                Event::Run(step) => {
                    complete &= judge::scan_step(&judge_context, &step, diagnostics, &mut built);
                }
            }
        }
    }
    complete
}

#[cfg(test)]
mod tests;
