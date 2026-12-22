mod slot;
mod walk;
use crate::carriers::{next_chunk, next_slot, Carry};
use crate::native_retry::{after, Exit, Path};
use tree_sitter::Node;

pub(super) enum Tail<'a> {
    Body(Vec<Node<'a>>),
    Loop {
        node: Node<'a>,
        label: Option<&'a str>,
        pending: Carry,
        scopes_pending: bool,
    },
    Switch {
        label: Option<&'a str>,
    },
}

#[derive(Clone, Copy)]
struct Targets {
    next: Path,
    broken: Path,
    continued: Path,
}

// The continuations of one retry loop, innermost first.
pub(super) struct Scan<'a> {
    pub(super) f: Node<'a>,
    pub(super) s: &'a str,
    pub(super) retry: Node<'a>,
    pub(super) names: Vec<(&'a str, &'a str)>,
    pub(super) forwards: bool,
    pub(super) tails: Vec<Tail<'a>>,
}

impl<'a> Scan<'a> {
    pub(super) fn run(&self) -> Path {
        self.walk(None).0
    }

    fn walk(&self, probe: Option<&slot::Probe<'a>>) -> (Path, Option<Path>) {
        let scoped = self.tails.iter().any(|t| {
            matches!(
                t,
                Tail::Loop {
                    scopes_pending: true,
                    ..
                }
            )
        });
        let mut uses = walk::Uses {
            scan: self,
            names: probe.map_or_else(|| self.names.clone(), |p| p.after.clone()),
            in_scope: probe.is_some() || !scoped,
            outer_loop: None,
            labels: Vec::new(),
            probe,
            left: false,
            seen: None,
        };
        let mut t = Targets {
            next: after(false, Exit::Success),
            broken: Path::Preserve,
            continued: Path::Preserve,
        };
        for tail in self.tails.iter().rev() {
            match tail {
                Tail::Body(body) => t.next = uses.block(body.clone(), t),
                Tail::Loop {
                    node,
                    label,
                    pending,
                    scopes_pending,
                } => {
                    let after_loop = t.next;
                    match probe.filter(|p| p.outer == *node) {
                        Some(p) => {
                            t.broken = Path::Checked;
                            t.continued = next_slot(p.fed, p.read_before, after_loop);
                            uses.names.clone_from(&p.inside);
                            uses.left = true;
                        }
                        None => {
                            t.broken = after_loop;
                            t.continued = next_chunk(*pending, after_loop);
                        }
                    }
                    t.next = t.continued;
                    uses.in_scope |= scopes_pending;
                    uses.outer_loop = Some(*node);
                    if let Some(name) = label {
                        uses.labels.push((name, t.broken, Some(t.continued)));
                    }
                }
                Tail::Switch { label } => {
                    t.broken = t.next;
                    if let Some(name) = label {
                        uses.labels.push((name, t.broken, None));
                    }
                }
            }
        }
        (t.next, uses.seen)
    }
}
