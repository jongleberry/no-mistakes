use super::super::{
    response::{forwards, mentions, nonempty},
    syntax::{children, text},
};
use super::exit;
use super::helpers::{empty, is_outer_binding};
use super::overwrite::overwrites;
use crate::carriers::Carry;
use crate::native_retry::{after, branches, Exit, Path};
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

pub(super) fn finish(
    f: Node<'_>,
    s: &str,
    names: Vec<(&str, &str)>,
    forwards_named: bool,
    tails: Vec<Tail<'_>>,
) -> Path {
    let scoped = tails.iter().any(|t| {
        matches!(
            t,
            Tail::Loop {
                scopes_pending: true,
                ..
            }
        )
    });
    let mut uses = Uses {
        f,
        s,
        names,
        forwards_named,
        in_scope: !scoped,
        outer_loop: None,
        labels: Vec::new(),
    };
    let mut t = Targets {
        next: after(false, Exit::Success),
        broken: Path::Preserve,
        continued: Path::Preserve,
    };
    for tail in tails.into_iter().rev() {
        match tail {
            Tail::Body(body) => t.next = uses.block(body, t),
            Tail::Loop {
                node,
                label,
                pending,
                scopes_pending,
            } => {
                let after_loop = t.next;
                t.broken = after_loop;
                t.continued = pending.next_chunk(after_loop);
                t.next = t.continued;
                uses.in_scope |= scopes_pending;
                uses.outer_loop = Some(node);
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
    t.next
}

struct Uses<'a> {
    f: Node<'a>,
    s: &'a str,
    names: Vec<(&'a str, &'a str)>,
    forwards_named: bool,
    in_scope: bool,
    outer_loop: Option<Node<'a>>,
    labels: Vec<(&'a str, Path, Option<Path>)>,
}

impl<'a> Uses<'a> {
    fn reads(&self, v: Node<'_>) -> bool {
        self.in_scope && self.names.iter().any(|(id, _)| mentions(v, self.s, id))
    }

    fn block(&self, body: Vec<Node<'a>>, mut t: Targets) -> Path {
        for n in body.into_iter().rev() {
            t.next = self.statement(n, t);
        }
        t.next
    }

    fn jump(&self, n: Node<'_>, unlabeled: Path, is_continue: bool) -> Path {
        let Some(id) = children(n).find(|c| c.kind() == "label_name") else {
            return unlabeled;
        };
        let name = text(id, self.s);
        self.labels
            .iter()
            .rev()
            .find(|(l, _, _)| *l == name)
            .and_then(|(_, b, c)| if is_continue { *c } else { Some(*b) })
            .unwrap_or(Path::Preserve)
    }

    fn is_outer(&self, outer: Node<'a>, n: Node<'a>, id: &str) -> bool {
        id != "_"
            && !self.names.iter().any(|(name, _)| *name == id)
            && is_outer_binding(self.f, outer, n, self.s, id)
    }

    // The next failing chunk replaces what this one stored.
    fn overwrites(&self, n: Node<'a>) -> bool {
        self.outer_loop
            .filter(|_| self.in_scope)
            .is_some_and(|outer| {
                let is_outer = |id: &str| self.is_outer(outer, n, id);
                overwrites(self.f, n, self.s, &self.names, &is_outer)
            })
    }

    fn collects(&self, n: Node<'a>) -> bool {
        let Some(outer) = self.outer_loop.filter(|_| self.in_scope) else {
            return false;
        };
        let is_outer = |id: &str| self.is_outer(outer, n, id);
        super::collect::collects(n, self.s, &self.names, &is_outer)
    }

    fn statement(&self, n: Node<'a>, t: Targets) -> Path {
        let s = self.s;
        match n.kind() {
            "block" | "statement_list" => return self.block(children(n).collect(), t),
            "break_statement" => return self.jump(n, t.broken, false),
            "continue_statement" => return self.jump(n, t.continued, true),
            "if_statement" => {
                let arm = |k: &str| {
                    n.child_by_field_name(k)
                        .map_or(t.next, |v| self.statement(v, t))
                };
                if self.in_scope && self.names.iter().any(|(_, f)| nonempty(n, s, f)) {
                    return arm("consequence");
                }
                if self.in_scope && self.names.iter().any(|(_, f)| empty(n, s, f)) {
                    return arm("alternative");
                }
                if children(n)
                    .take_while(|v| v.kind() != "block")
                    .any(|v| self.reads(v))
                {
                    return Path::Preserve;
                }
                return branches(arm("consequence"), arm("alternative"));
            }
            "return_statement"
                if self.in_scope && self.forwards_named && children(n).next().is_none() =>
            {
                return Path::Return;
            }
            "return_statement"
                if self.in_scope && self.names.iter().any(|(id, f)| forwards(n, s, id, f)) =>
            {
                return Path::Return;
            }
            _ if self.overwrites(n) => return t.next,
            _ if self.collects(n) => return Path::Checked,
            _ => {}
        }
        after(self.reads(n), exit(n, s, t.next))
    }
}
