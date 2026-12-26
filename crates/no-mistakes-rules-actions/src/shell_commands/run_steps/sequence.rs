//! Recursive collection of foreground and `parallel` run steps.

use super::{RunStep, Scope};
use crate::docker_build_secrets::secret_expr::mask_github_expressions;
use crate::run_scripts::is_bourne_step;
use crate::yaml_document::{Document, Kind};
use crate::yaml_parallel::{scan_steps, ParallelStep};
use crate::yaml_traversal::AliasTraversal as Traversal;

struct RunScan<'a> {
    document: &'a Document,
    source: &'a str,
    scope: &'a Scope,
}

pub(super) fn collect(
    document: &Document,
    source: &str,
    owner: usize,
    default_posix: Option<bool>,
    scope: &Scope,
    out: &mut Vec<RunStep>,
    traversal: &mut Traversal,
) {
    let steps = document
        .field(owner, "steps")
        .and_then(|id| document.sequence(id))
        .unwrap_or_default();
    let collector = RunScan {
        document,
        source,
        scope,
    };
    let mut visit = |step: usize, parallel: ParallelStep| {
        collect_step(&collector, step, default_posix, parallel, out);
    };
    scan_steps(document, steps, traversal, &mut visit);
}

fn collect_step(
    collector: &RunScan<'_>,
    step: usize,
    default_posix: Option<bool>,
    parallel: ParallelStep,
    out: &mut Vec<RunStep>,
) {
    let Some(run) = collector.document.field(step, "run") else {
        return;
    };
    let shell = collector
        .document
        .field(step, "shell")
        .and_then(|id| collector.document.scalar(id));
    let node = collector.document.resolved(run);
    let (Kind::String(text), Some(span)) = (&node.kind, node.bytes.clone()) else {
        return;
    };
    if !is_bourne_step(shell, default_posix.unwrap_or(true)) {
        return;
    }
    let line = node.line;
    let Some(script) = mask_github_expressions(text) else {
        return;
    };
    if collector.source.get(span.clone()).is_some() {
        out.push(RunStep {
            script,
            text: text.clone(),
            span,
            line,
            alias_line: collector
                .document
                .is_alias(step)
                .then(|| collector.document.nodes[step].line),
            job: collector.scope.job.clone(),
            step: parallel.order,
            root: collector.scope.root,
            job_node: collector.scope.job_node,
            step_node: step,
            parallel_group: parallel.group,
            parallel_definitely_runs: parallel.definitely_runs,
        });
    }
}
