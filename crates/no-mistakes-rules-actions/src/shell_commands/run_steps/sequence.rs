//! Recursive collection of foreground and `parallel` run steps.

use super::{RunStep, Scope};
use crate::docker_build_secrets::secret_expr::mask_github_expressions;
use crate::run_scripts::is_bourne_step;
use crate::yaml_document::{Document, Kind};
use crate::yaml_traversal::AliasTraversal as Traversal;

struct RunScan<'a> {
    document: &'a Document,
    source: &'a str,
    scope: &'a Scope,
}

#[derive(Clone, Copy)]
struct ParallelState {
    order: Option<usize>,
    group: Option<usize>,
    definitely_runs: bool,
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
    collect_sequence(
        &collector,
        steps,
        default_posix,
        ParallelState {
            order: None,
            group: None,
            definitely_runs: true,
        },
        &mut Vec::new(),
        out,
        traversal,
    );
}

fn collect_sequence(
    collector: &RunScan<'_>,
    steps: &[usize],
    default_posix: Option<bool>,
    parallel: ParallelState,
    active: &mut Vec<usize>,
    out: &mut Vec<RunStep>,
    traversal: &mut Traversal,
) {
    for (index, &step) in steps.iter().enumerate() {
        if !traversal.charge() {
            return;
        }
        let order = parallel.order.unwrap_or(index);
        if let Some(group) = collector.document.field(step, "parallel") {
            let resolved = collector.document.resolved_id(group);
            if !active.contains(&resolved) {
                if active.len() == 256 {
                    traversal.limit();
                    return;
                }
                if let Some(nested) = collector.document.sequence(group) {
                    active.push(resolved);
                    collect_sequence(
                        collector,
                        nested,
                        default_posix,
                        ParallelState {
                            order: Some(order),
                            group: parallel.group.or(Some(step)),
                            definitely_runs: parallel.definitely_runs
                                && collector.document.field(step, "if").is_none(),
                        },
                        active,
                        out,
                        traversal,
                    );
                    active.pop();
                }
            }
        }
        let Some(run) = collector.document.field(step, "run") else {
            continue;
        };
        let shell = collector
            .document
            .field(step, "shell")
            .and_then(|id| collector.document.scalar(id));
        let node = collector.document.resolved(run);
        let (Kind::String(text), Some(span)) = (&node.kind, node.bytes.clone()) else {
            continue;
        };
        if !is_bourne_step(shell, default_posix.unwrap_or(true)) {
            continue;
        }
        let line = node.line;
        let Some(script) = mask_github_expressions(text) else {
            continue;
        };
        if collector.source.get(span.clone()).is_some() {
            out.push(RunStep {
                script,
                text: text.clone(),
                span,
                line,
                job: collector.scope.job.clone(),
                step: order,
                root: collector.scope.root,
                job_node: collector.scope.job_node,
                step_node: step,
                parallel_group: parallel.group,
                parallel_definitely_runs: parallel.definitely_runs,
            });
        }
    }
}
