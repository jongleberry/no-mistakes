mod arms;
mod collect;
mod flow;
mod helpers;
mod slot;
mod transfers;
mod walk;
use super::Tail;
use crate::carriers::{next_chunk, next_slot};
use crate::native_retry::{after, Exit, Path};
use helpers::{carried, Targets};

// The continuations of one retry loop, outermost first.
#[derive(Clone, Copy)]
pub(super) struct Scan<'s, 'a> {
    pub(super) tails: &'s [Tail<'a>],
    pub(super) start: u32,
    pub(super) pending: &'a str,
    pub(super) out: &'a str,
    pub(super) key: &'a str,
}

pub(super) fn finish(tails: &[Tail<'_>], start: u32, pending: &str, out: &str, key: &str) -> Path {
    Scan {
        tails,
        start,
        pending,
        out,
        key,
    }
    .walk(None)
    .0
}

impl Scan<'_, '_> {
    fn walk(&self, probe: Option<&slot::Probe<'_>>) -> (Path, Option<Path>) {
        let mut uses = walk::Uses::new(*self, probe);
        let mut t = Targets {
            next: after(false, Exit::Success),
            broken: Path::Preserve,
            continued: Path::Preserve,
        };
        for tail in self.tails {
            match tail {
                Tail::Body(body) => t.next = uses.block(body, t),
                Tail::Finally(body) => t = uses.finally(body, t),
                Tail::Handlers(handlers) => uses.catch(handlers, t),
                Tail::Loop {
                    target,
                    body,
                    outer_bindings,
                } => {
                    let after_loop = t.next;
                    let pending = carried(*target, body, self.start, self.pending);
                    match probe.filter(|p| std::ptr::eq(p.outer, *body)) {
                        Some(p) => {
                            t.broken = Path::Checked;
                            t.continued = next_slot(p.fed, p.read_before, after_loop);
                            uses.enter(p);
                        }
                        None => {
                            t.broken = after_loop;
                            t.continued = next_chunk(pending, after_loop);
                        }
                    }
                    t.next = t.continued;
                    uses.outer = Some((body, outer_bindings));
                }
            }
        }
        (t.next, uses.seen)
    }
}
