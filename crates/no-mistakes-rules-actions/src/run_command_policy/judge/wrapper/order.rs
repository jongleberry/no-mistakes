//! `requireWrapper.maxPerStep`: how many wrapped commands a step can start one
//! after another. Each has its own limit, so in turn they add up.

use super::resolve::Run;
use super::Node;
use std::cell::RefCell;
use std::collections::BTreeMap;

mod count;
mod read;
#[cfg(test)]
mod tests;

/// The wrapped commands a part of a script starts.
pub(super) enum Runs {
    /// This many in turn, at a line.
    Wrapped(usize, usize),
    /// A call of a function, at a line.
    Call(String, usize),
    /// A loop, which can run its body any number of times.
    Repeated(Box<Runs>),
    InTurn(Vec<Runs>),
    /// Parts that run at the same time, or of which only one runs.
    Longest(Vec<Runs>),
}

impl Runs {
    pub(super) fn none() -> Self {
        Self::InTurn(Vec::new())
    }
}

/// The functions of one shell. A here-document and a `trap` action share them
/// with the script they are in.
#[derive(Default)]
pub(super) struct Shell {
    bodies: RefCell<BTreeMap<String, Vec<Runs>>>,
}

/// What each command and here-document of one text starts, by node.
#[derive(Default)]
pub(super) struct Order {
    started: RefCell<BTreeMap<usize, Vec<Runs>>>,
}

impl Order {
    pub(super) fn add(&self, node: Node<'_>, runs: Runs) {
        let mut started = self.started.borrow_mut();
        started.entry(node.id()).or_default().push(runs);
    }
}

impl Run<'_, '_> {
    /// Record what this command starts under the wrapper.
    pub(super) fn starts(&self, runs: Runs) {
        self.script.order.add(self.node, runs);
    }

    /// `xargs` starts its command over and over.
    pub(super) fn repeats(&self) {
        let mut started = self.script.order.started.borrow_mut();
        if let Some(runs) = started.remove(&self.node.id()) {
            let repeated = Runs::Repeated(Box::new(Runs::InTurn(runs)));
            started.insert(self.node.id(), vec![repeated]);
        }
    }
}
