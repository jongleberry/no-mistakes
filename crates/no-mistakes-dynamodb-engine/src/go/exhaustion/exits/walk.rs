use super::super::super::{
    response::{forwards, mentions, nonempty},
    retry::compact,
    syntax::{children, text},
};
use super::super::collect::{collects, Store};
use super::super::exit;
use super::super::helpers::{empty, is_outer_binding};
use super::{slot::Probe, Scan, Targets};
use crate::native_retry::{after, branches, Path};
use tree_sitter::Node;

pub(super) struct Uses<'s, 'a> {
    pub(super) scan: &'s Scan<'a>,
    pub(super) names: Vec<(&'a str, &'a str)>,
    pub(super) in_scope: bool,
    pub(super) outer_loop: Option<Node<'a>>,
    pub(super) labels: Vec<(&'a str, Path, Option<Path>)>,
    pub(super) probe: Option<&'s Probe<'a>>,
    // Set once a probe is inside the loop that overwrites its slot.
    pub(super) left: bool,
    pub(super) seen: Option<Path>,
}

impl<'a> Uses<'_, 'a> {
    fn reads(&self, v: Node<'_>) -> bool {
        self.in_scope
            && self
                .names
                .iter()
                .any(|(id, _)| mentions(v, self.scan.s, id))
    }

    pub(super) fn block(&mut self, body: Vec<Node<'a>>, mut t: Targets) -> Path {
        for n in body.into_iter().rev() {
            t.next = self.statement(n, t);
        }
        t.next
    }

    fn jump(&self, n: Node<'_>, unlabeled: Path, is_continue: bool) -> Path {
        let Some(id) = children(n).find(|c| c.kind() == "label_name") else {
            return unlabeled;
        };
        let name = text(id, self.scan.s);
        self.labels
            .iter()
            .rev()
            .find(|(l, _, _)| *l == name)
            .and_then(|(_, b, c)| if is_continue { *c } else { Some(*b) })
            .unwrap_or(Path::Preserve)
    }

    fn store(&mut self, n: Node<'a>, t: Targets) -> Option<Path> {
        if self.probe.is_some_and(|p| p.at == n) {
            self.seen = Some(self.seen.map_or(t.next, |seen| branches(seen, t.next)));
            return Some(t.next);
        }
        let outer = self.outer_loop.filter(|_| self.in_scope)?;
        let (f, s) = (self.scan.f, self.scan.s);
        let is_outer = |id: &str| {
            id != "_"
                && !self.names.iter().any(|(name, _)| *name == id)
                && is_outer_binding(f, outer, n, s, id)
        };
        match collects(n, s, &self.names, &is_outer) {
            Store::No => None,
            Store::Adds => Some(Path::Checked),
            // Another slot is overwritten the same way, so it saves nothing here.
            Store::Over(..) if self.probe.is_some() => Some(t.next),
            Store::Over(target, value) => {
                Some(match self.scan.overwritten(outer, n, target, value) {
                    Path::Discard => t.next,
                    path => path,
                })
            }
        }
    }

    // A parked slot is tested against nil as well as by length.
    fn tests(&self, n: Node<'_>, op: &str) -> bool {
        self.probe.is_some_and(|p| {
            self.names.iter().any(|(id, _)| *id == p.name)
                && n.child_by_field_name("condition")
                    .is_some_and(|c| compact(c, self.scan.s) == format!("{}{op}nil", p.name))
        })
    }

    fn branch(&mut self, n: Node<'a>, t: Targets) -> Path {
        let s = self.scan.s;
        let mut arm = |k: &str| {
            n.child_by_field_name(k)
                .map_or(t.next, |v| self.statement(v, t))
        };
        let (yes, no) = (arm("consequence"), arm("alternative"));
        if self.in_scope
            && (self.tests(n, "!=") || self.names.iter().any(|(_, f)| nonempty(n, s, f)))
        {
            return yes;
        }
        if self.in_scope && (self.tests(n, "==") || self.names.iter().any(|(_, f)| empty(n, s, f)))
        {
            return no;
        }
        if children(n)
            .take_while(|v| v.kind() != "block")
            .any(|v| self.reads(v))
        {
            return Path::Preserve;
        }
        branches(yes, no)
    }

    fn statement(&mut self, n: Node<'a>, t: Targets) -> Path {
        let s = self.scan.s;
        match n.kind() {
            "block" | "statement_list" => return self.block(children(n).collect(), t),
            "break_statement" => return self.jump(n, t.broken, false),
            "continue_statement" => return self.jump(n, t.continued, true),
            "if_statement" => return self.branch(n, t),
            // Leaving the loop keeps the slot; after it, only the last chunk.
            "return_statement" if self.probe.is_some() => {
                if self.left || super::super::returns_error(n, s) {
                    return Path::Checked;
                }
                if self.names.iter().any(|(id, f)| forwards(n, s, id, f)) {
                    return Path::Return;
                }
            }
            "return_statement"
                if self.in_scope && self.scan.forwards && children(n).next().is_none() =>
            {
                return Path::Return;
            }
            "return_statement"
                if self.in_scope && self.names.iter().any(|(id, f)| forwards(n, s, id, f)) =>
            {
                return Path::Return;
            }
            _ => {
                if let Some(path) = self.store(n, t) {
                    return path;
                }
            }
        }
        after(self.reads(n), exit(n, s, t.next))
    }
}
