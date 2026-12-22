//! A plain `=` to an outer variable inside the chunk loop. The next failing
//! chunk repeats it, so it saves the leftovers only when the path leaves the
//! loop, or the variable's earlier value is carried forward.
use super::super::super::{
    response::mentions,
    syntax::{children, executable, text},
};
use super::super::flow::{flow, holds};
use super::Scan;
use crate::carriers::Carry;
use crate::native_retry::Path;
use tree_sitter::Node;

pub(super) struct Probe<'a> {
    pub(super) at: Node<'a>,
    pub(super) name: &'a str,
    pub(super) outer: Node<'a>,
    pub(super) fed: Carry,
    pub(super) read_before: bool,
    pub(super) inside: Vec<(&'a str, &'a str)>,
    pub(super) after: Vec<(&'a str, &'a str)>,
}

impl<'a> Scan<'a> {
    // `Discard` means some route reaches the next chunk without keeping them.
    pub(super) fn overwritten(
        &self,
        outer: Node<'a>,
        at: Node<'a>,
        target: Node<'a>,
        value: Node<'a>,
    ) -> Path {
        let (s, name) = (self.s, text(target, self.s));
        if let Some(path) = self.only_when_empty(outer, at, name) {
            return path;
        }
        let spelled = |n: Node<'_>| text(n, s) == name;
        let Some(body) = outer.child_by_field_name("body") else {
            return Path::Preserve;
        };
        if holds(body, self.retry, at.start_byte(), s, name, value) {
            return Path::Checked;
        }
        let pending = self.names.first().map_or("", |(id, _)| *id);
        let fed = flow(body, self.retry.start_byte(), s, name).of(pending);
        let read_before = executable(outer, false)
            .take_while(|n| n.start_byte() < self.retry.end_byte())
            .any(spelled);
        let mut inside = self.names.clone();
        inside.push((name, name));
        let after = if fed == Carry::Yes {
            inside.clone()
        } else if self.guarded(outer, at) {
            vec![(name, name)]
        } else {
            Vec::new()
        };
        let probe = Probe {
            at,
            name,
            outer,
            fed,
            read_before,
            inside,
            after,
        };
        match self.walk(Some(&probe)).1 {
            Some(Path::Return) => Path::Checked,
            seen => seen.unwrap_or(Path::Preserve),
        }
    }

    // `if last == nil { last = pending }` keeps the first chunk, not every one.
    fn only_when_empty(&self, outer: Node<'a>, at: Node<'a>, name: &str) -> Option<Path> {
        let test = enclosing(outer, at).find(|n| {
            n.kind() == "if_statement"
                && n.child_by_field_name("condition")
                    .is_some_and(|c| mentions(c, self.s, name))
        })?;
        let other = test.child_by_field_name("alternative").is_some()
            || test.parent().is_some_and(|p| p.kind() == "if_statement");
        Some(if other { Path::Checked } else { Path::Preserve })
    }

    // Written only while chunks have leftovers, so a later success keeps it.
    fn guarded(&self, outer: Node<'a>, at: Node<'a>) -> bool {
        let tests = |n: Node<'_>| {
            n.kind() == "if_statement"
                && n.child_by_field_name("condition")
                    .is_some_and(|c| self.names.iter().any(|(id, _)| mentions(c, self.s, id)))
        };
        std::iter::once(at).chain(enclosing(outer, at)).any(|n| {
            tests(n)
                || std::iter::successors(n.prev_named_sibling(), |p| p.prev_named_sibling())
                    .filter(|p| p.start_byte() >= self.retry.end_byte())
                    .any(|p| tests(p) && exits(p))
        })
    }
}

fn exits(n: Node<'_>) -> bool {
    n.child_by_field_name("consequence")
        .and_then(|b| children(b).next())
        .and_then(|l| children(l).last())
        .is_some_and(|l| {
            matches!(
                l.kind(),
                "break_statement" | "continue_statement" | "return_statement"
            )
        })
}

fn enclosing<'a>(outer: Node<'a>, at: Node<'a>) -> impl Iterator<Item = Node<'a>> {
    std::iter::successors(at.parent(), Node::parent).take_while(move |n| *n != outer)
}
