//! Docker image references in workflow `run:` shell scripts.

mod action_builds;
mod binding_updates;
mod built;
mod docker;
mod env;
mod execution_scope;
mod judge;
mod parallel;
mod reads;
mod shell_env;
mod target_env;
mod unsets;
mod wrapper_env;

use super::super::options::CompiledOptions;
use super::super::policy::{canonicalize_image, finding};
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

    fn parallel_group(&self) -> Option<usize> {
        match self {
            Self::Run(step) => step.parallel_group,
            Self::Build(build) => build.parallel_group,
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

pub(super) fn nested_step_definitely_runs(
    document: &Document,
    step_node: usize,
    parallel_definitely_runs: bool,
) -> bool {
    step_definitely_runs(document, step_node) && parallel_definitely_runs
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
    let run_steps = run_step_occurrences(document, input.source, start_root);
    for step in run_steps.steps {
        groups
            .entry((step.root, step.job.clone()))
            .or_default()
            .push(Event::Run(step));
    }
    let action_builds = action_builds::collect(document, start_root);
    for build in action_builds.builds {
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
    if run_steps.limited || action_builds.limited {
        let line = document
            .roots()
            .first()
            .and_then(|&root| document.node_line(root))
            .unwrap_or(1);
        diagnostics.unanalyzable(
            input.audit.unanalyzable,
            finding(
                input.rel,
                line,
                "unanalyzable",
                "YAML run-step traversal exceeded its budget; simplify nested aliases so this check can verify the file.".to_owned(),
            ),
        );
        complete = false;
    }
    for (_, mut events) in groups {
        events.sort_by_key(Event::step);
        let mut built = built::BuiltImages::default();
        let mut index = 0;
        while index < events.len() {
            if let Some(group) = events[index].parallel_group() {
                let start = index;
                while index < events.len() && events[index].parallel_group() == Some(group) {
                    index += 1;
                }
                let (scan_complete, after) = parallel::scan_group(
                    &judge_context,
                    &events[start..index],
                    &built,
                    diagnostics,
                );
                complete &= scan_complete;
                built = after;
            } else {
                complete &= scan_event(&judge_context, &events[index], diagnostics, &mut built);
                index += 1;
            }
        }
    }
    complete
}

fn scan_event(
    context: &judge::ScanContext<'_>,
    event: &Event,
    diagnostics: &mut AnalysisDiagnostics,
    built: &mut built::BuiltImages,
) -> bool {
    match event {
        Event::Build(action_build) => {
            let certainty = if nested_step_definitely_runs(
                context.document,
                action_build.step_node,
                action_build.parallel_definitely_runs,
            ) {
                built::BuildCertainty::Certain
            } else {
                built::BuildCertainty::Uncertain
            };
            insert_action_build(context.document, action_build, built, certainty);
            true
        }
        Event::Run(step) => judge::scan_step(context, step, diagnostics, built),
    }
}

fn insert_action_build(
    document: &Document,
    action_build: &ActionBuild,
    built: &mut built::BuiltImages,
    certainty: built::BuildCertainty,
) {
    let target_env = env::literal_env_parts(
        document,
        action_build.root,
        action_build.job_node,
        action_build.step_node,
    );
    let target = docker::target_from_environment(&target_env);
    for tag in &action_build.tags {
        if let Some(key) = docker::built_image_key(&target, tag) {
            built.insert(key, certainty);
        }
    }
}

#[cfg(test)]
mod tests;
