#[path = "extract_held_client_detached.rs"]
mod detached;
#[path = "extract_held_client_returns.rs"]
mod returns;
#[path = "extract_held_client_suspension.rs"]
mod suspension;
use super::extract_held_client::HeldClientCheckout;
use super::extract_held_client_awaited_calls::collect_awaited_calls;
use super::ImportCollector;
use crate::fx::FxHashSet;
use oxc_ast::ast::{AwaitExpression, Statement};
use oxc_ast_visit::Visit;
use oxc_span::Span;

pub(super) type BackEdges = crate::fx::FxHashMap<(u32, u32), Edge>;

#[derive(Default)]
pub(super) struct Edge {
    pub(super) header: Vec<std::ops::Range<u32>>,
    pub(super) body_start: Option<u32>,
}

impl ImportCollector {
    pub(super) fn note_held_client_await(&mut self, await_expr: &AwaitExpression<'_>) {
        if !self.value_flow.held_client.enabled {
            return;
        }
        let promise_is_global = self.callee_binding_scope("Promise").is_none();
        collect_awaited_calls(
            &await_expr.argument,
            promise_is_global,
            &mut self.value_flow.held_client.awaited_calls,
        );
    }

    pub(super) fn note_held_client_returned_expr(&mut self, expr: &oxc_ast::ast::Expression<'_>) {
        if !self.value_flow.held_client.enabled {
            return;
        }
        let promise_is_global = self.callee_binding_scope("Promise").is_none();
        detached::mark_unawaited_in_returned(
            expr,
            promise_is_global,
            &mut self.value_flow.held_client.detached_results,
        );
    }

    pub(super) fn note_held_client_promise_joins(&mut self, statements: &[Statement<'_>]) {
        if !self.value_flow.held_client.enabled {
            return;
        }
        JoinScan::run(self, statements, || {});
    }
}

impl JoinScan<'_> {
    fn run(collector: &mut ImportCollector, statements: &[Statement<'_>], visit_branch: impl Fn()) {
        let mut scan = JoinScan {
            uses: Default::default(),
            finalizers: Vec::new(),
            returns: Default::default(),
            releases: Default::default(),
            branches: Vec::new(),
            loops: Vec::new(),
            produced: FxHashSet::default(),
            suspensions: Vec::new(),
            promise_is_global: collector.callee_binding_scope("Promise").is_none(),
        };
        for statement in statements {
            scan.visit_statement(statement);
        }
        scan.uses.collect(
            statements,
            &mut collector.value_flow.held_client.detached_results,
        );
        let owner = collector.current_function_id();
        let checkouts = &collector.value_flow.held_client.checkouts;
        let awaited = &mut collector.value_flow.held_client.awaited_calls;
        for call in scan.produced {
            // Only discard a suspension when the AST proves the two sites
            // are in opposite arms. A join on even one possible path counts.
            // Returning a value adopts only its producers. A real suspension
            // can resume every saved promise that reached it.
            // Only enclosing branches can exclude a suspension. Select them
            // once per producer instead of rescanning every branch per pair.
            let excluded: Vec<_> = scan
                .branches
                .iter()
                .filter(|(yes, _)| {
                    visit_branch();
                    (yes.start..yes.end).contains(&call.0)
                })
                .map(|(_, no)| no.start..no.end)
                .collect();
            let possible = scan
                .suspensions
                .iter()
                .chain(scan.returns.sites(call))
                .copied()
                .filter(|&at| {
                    (at > call.0
                        || scan
                            .loops
                            .iter()
                            .any(|span| span.start <= at && call.0 < span.end))
                        && !excluded.iter().any(|range| range.contains(&at))
                });
            // The transaction helper is resolved later. Its hold spans the
            // callback even if an unrelated local checkout ends earlier.
            if possible.clone().next().is_some() {
                collector.value_flow.held_client.callback_joins.insert(call);
            }
            if suspension_while_held(
                call.0,
                owner,
                checkouts,
                possible,
                &scan.releases,
                |at, connect, covered| {
                    scan.loops.iter().any(|span| {
                        span.start <= at
                            && call.0 < span.end
                            && collector
                                .held_client_back_edges
                                .get(&(span.end, connect))
                                .is_some_and(|edge| {
                                    edge.header.iter().any(|range| range.contains(&at))
                                        || (covered
                                            && edge.body_start.is_some_and(|start| start <= at))
                                })
                    })
                },
            ) {
                awaited.insert(call);
            }
        }
    }
}

struct JoinScan<'a> {
    uses: detached::Uses<'a>,
    finalizers: Vec<Span>,
    returns: returns::Returns<'a>,
    releases: crate::fx::FxHashSet<(u32, u32)>,
    branches: Vec<(Span, Span)>,
    loops: Vec<Span>,
    produced: FxHashSet<(u32, u32)>,
    suspensions: Vec<u32>,
    promise_is_global: bool,
}

pub(super) fn suspension_while_held(
    call_at: u32,
    owner: Option<crate::extract::CallableId>,
    checkouts: &[HeldClientCheckout],
    mut suspensions: impl Iterator<Item = u32>,
    releases: &FxHashSet<(u32, u32)>,
    carried: impl Fn(u32, u32, bool) -> bool,
) -> bool {
    let mut connects = Vec::new();
    for checkout in checkouts {
        if checkout.owner == owner
            && checkout.hold_start <= call_at
            && call_at < checkout.hold_end
            && !releases.contains(&(call_at, checkout.hold_end))
            && !connects.contains(&checkout.connect_call_start)
        {
            connects.push(checkout.connect_call_start);
        }
    }
    if connects.is_empty() {
        return false;
    }
    suspensions.any(|at| {
        connects.iter().any(|&connect| {
            let covered = checkouts.iter().any(|checkout| {
                checkout.owner == owner
                    && checkout.connect_call_start == connect
                    && checkout.hold_start <= at
                    && at < checkout.hold_end
            });
            if at > call_at {
                covered
            } else {
                carried(at, connect, covered)
            }
        })
    })
}

#[cfg(test)]
#[path = "extract_held_client_promise_join/tests.rs"]
mod branch_work_tests;
