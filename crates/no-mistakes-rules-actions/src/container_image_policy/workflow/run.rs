//! Docker image references in workflow `run:` shell scripts.

mod action_builds;
mod binding_updates;
mod built;
mod container_env;
mod docker;
mod env;
mod event;
mod execution_scope;
mod exports;
mod identity;
mod judge;
mod parallel;
mod printfs;
mod reads;
mod shell_env;
mod target_env;
mod unsets;
mod wrapper_env;

use super::super::options::CompiledOptions;
use super::super::policy::finding;
use crate::script_expressions::step_run_lines;
use crate::shell_commands::run_step_occurrences;
use crate::yaml_document::Document;
use event::{scan_event, Event};
pub(super) use exports::ExportedEnv;
use no_mistakes_rule_kernel::allow_usage::AuditContext;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::collections::BTreeMap;

pub(super) fn step_definitely_runs(document: &Document, step_node: usize) -> bool {
    document.field(step_node, "if").is_none() && !tolerates_failure(document, step_node)
}

fn tolerates_failure(document: &Document, step_node: usize) -> bool {
    document
        .field(step_node, "continue-on-error")
        .and_then(|value| document.scalar_or_primitive(value))
        .is_some_and(|value| !value.trim().eq_ignore_ascii_case("false"))
}

/// Whether this step runs only while every earlier required step succeeded.
/// GitHub gives a step without `if` an implicit `success()` condition; any
/// other condition may still run after a failed build.
pub(super) fn step_success_correlated(document: &Document, step_node: usize) -> bool {
    let Some(value) = document
        .field(step_node, "if")
        .and_then(|value| document.scalar_or_primitive(value))
    else {
        return document.field(step_node, "if").is_none();
    };
    let condition = value.trim();
    let condition = condition
        .strip_prefix("${{")
        .and_then(|inner| inner.strip_suffix("}}"))
        .unwrap_or(condition)
        .trim();
    condition.eq_ignore_ascii_case("success()")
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
        located_lines: judge::lines::LocatedLines::new(&located),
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
        let mut exported = ExportedEnv::default();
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
                    &mut exported,
                    diagnostics,
                );
                complete &= scan_complete;
                built = after;
            } else {
                complete &= scan_event(
                    &judge_context,
                    &events[index],
                    diagnostics,
                    &mut built,
                    &mut exported,
                );
                index += 1;
            }
        }
    }
    complete
}

#[cfg(test)]
mod tests;
