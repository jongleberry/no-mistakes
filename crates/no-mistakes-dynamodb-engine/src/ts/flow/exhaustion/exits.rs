mod arms;
mod flow;
mod helpers;
mod mutate;
mod slot;
mod transfers;
mod walk;
use super::Tail;
use crate::carriers::{next_chunk, next_slot};
use crate::flow_index::FlowIndex;
use crate::native_retry::{after, Exit, Path};
use helpers::{carried, scopes_pending, Targets};
use oxc_span::GetSpan;

// The continuations of one retry loop, outermost first.
#[derive(Clone, Copy)]
pub(super) struct Scan<'s, 'a, 'b> {
    flow: &'s FlowIndex,
    pending: &'s str,
    pending_decl: Option<usize>,
    response: Option<&'s str>,
    retry_start: usize,
    outer: &'s [Tail<'a, 'b>],
}

pub(super) fn finish(
    flow: &FlowIndex,
    pending: &str,
    pending_decl: Option<usize>,
    response: Option<&str>,
    retry_start: usize,
    outer: &[Tail<'_, '_>],
) -> Path {
    Scan {
        flow,
        pending,
        pending_decl,
        response,
        retry_start,
        outer,
    }
    .walk(None)
    .0
}

impl Scan<'_, '_, '_> {
    fn walk(&self, probe: Option<&slot::Probe<'_>>) -> (Path, Option<Path>) {
        let decl = self.pending_decl;
        let scoped = self
            .outer
            .iter()
            .any(|t| matches!(t, Tail::Loop { stmt, .. } if scopes_pending(stmt, decl)));
        let mut uses = walk::Uses::new(*self, probe, probe.is_some() || !scoped);
        let mut targets = Targets {
            next: after(false, Exit::Success),
            thrown: after(false, Exit::Failure),
            broken: Path::Preserve,
            continued: Path::Preserve,
        };
        for tail in self.outer {
            match tail {
                Tail::Body(body) => targets.next = uses.block(body, targets),
                Tail::Finally(body) => targets = uses.finally(body, targets),
                Tail::Catch(body) => targets.thrown = uses.block(body, targets),
                Tail::Switch { label } => {
                    targets.broken = targets.next;
                    if let Some(name) = label {
                        uses.labels.push((name, targets.broken, None));
                    }
                }
                Tail::Loop { stmt, label } => {
                    let after_loop = targets.next;
                    let pending = carried(stmt, self.pending, decl, self.retry_start);
                    match probe.filter(|p| p.outer == stmt.span()) {
                        Some(p) => {
                            targets.broken = Path::Checked;
                            targets.continued = next_slot(p.fed, p.read_before, after_loop);
                            uses.enter(p);
                        }
                        None => {
                            targets.broken = after_loop;
                            targets.continued = next_chunk(pending, after_loop);
                        }
                    }
                    targets.next = targets.continued;
                    uses.in_scope |= scopes_pending(stmt, decl);
                    uses.outer = Some(*stmt);
                    if let Some(name) = label {
                        uses.labels
                            .push((name, targets.broken, Some(targets.continued)));
                    }
                }
            }
        }
        (targets.next, uses.seen)
    }
}
