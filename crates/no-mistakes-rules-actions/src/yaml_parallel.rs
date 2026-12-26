//! Steps in workflow order, expanding pseudo-steps named `parallel`.

use crate::yaml_document::Document;
use crate::yaml_traversal::AliasTraversal as Traversal;

/// Where one concrete step sits in a `parallel` group.
#[derive(Clone, Copy)]
pub(crate) struct ParallelStep {
    pub(crate) order: usize,
    pub(crate) group: Option<usize>,
    pub(crate) definitely_runs: bool,
}

#[derive(Clone, Copy)]
struct ParallelState {
    order: Option<usize>,
    group: Option<usize>,
    definitely_runs: bool,
}

/// Visit every step in `steps`, including nested parallel branches, in source order.
pub(crate) fn scan_steps(
    document: &Document,
    steps: &[usize],
    traversal: &mut Traversal,
    visit: &mut dyn FnMut(usize, ParallelStep),
) {
    scan_sequence(
        document,
        steps,
        ParallelState {
            order: None,
            group: None,
            definitely_runs: true,
        },
        &mut Vec::new(),
        traversal,
        visit,
    );
}

fn scan_sequence(
    document: &Document,
    steps: &[usize],
    parallel: ParallelState,
    active: &mut Vec<usize>,
    traversal: &mut Traversal,
    visit: &mut dyn FnMut(usize, ParallelStep),
) {
    for (index, &step) in steps.iter().enumerate() {
        if !traversal.charge() {
            return;
        }
        let order = parallel.order.unwrap_or(index);
        if let Some(group) = document.field(step, "parallel") {
            let resolved = document.resolved_id(group);
            if !active.contains(&resolved) {
                if active.len() == 256 {
                    traversal.limit();
                    return;
                }
                if let Some(nested) = document.sequence(group) {
                    active.push(resolved);
                    scan_sequence(
                        document,
                        nested,
                        ParallelState {
                            order: Some(order),
                            group: parallel.group.or(Some(step)),
                            definitely_runs: parallel.definitely_runs
                                && document.field(step, "if").is_none(),
                        },
                        active,
                        traversal,
                        visit,
                    );
                    active.pop();
                }
            }
        }
        visit(
            step,
            ParallelStep {
                order,
                group: parallel.group,
                definitely_runs: parallel.definitely_runs,
            },
        );
    }
}
