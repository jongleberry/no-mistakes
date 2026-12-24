//! `requireWrapper.maxPerStep`: how many wrapped commands a step can start one
//! after another. Each has its own limit, so in turn they add up.

use super::resolve::Run;
use super::Node;
use flow::Jump;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

mod count;
mod flow;
mod limit;
mod path;
mod read;
#[cfg(test)]
mod tests;

/// What a part of a script does that matters for the count.
pub(super) enum Runs {
    /// A wrapped command, at a line.
    Wrapped(usize),
    /// A call of a function, at a line.
    Call(String, usize),
    Jump(Jump),
    /// `break 2`, `continue "$n"`: a jump to a place that is not followed.
    AnyJump,
    /// `wait`, for all jobs or only some.
    Wait {
        all: bool,
    },
    InTurn(Vec<Runs>),
    /// In a shell of its own, which `exit` ends.
    Subshell(Box<Runs>),
    Background(Box<Runs>),
    /// A command, and what runs at the same time.
    Beside(Box<Runs>, Vec<Runs>),
    /// One of the branches of an `if` or `case`, after its condition.
    Branches {
        condition: Box<Runs>,
        /// The script decides, and not a wrapped command that fails or passes.
        test: bool,
        branches: Vec<Runs>,
    },
    /// `a && b || c`. Each operator is `&&` or not. `test` is as above, for any
    /// operand before the last.
    List {
        first: Box<Runs>,
        rest: Vec<(bool, Runs)>,
        test: bool,
    },
    /// A loop over a literal list of this length.
    Times(usize, Box<Runs>),
    /// A loop with a condition, for an unknown number of rounds.
    Repeated(Box<Runs>, Box<Runs>),
    /// A `trap` action, and whether the shell surely runs it at its end.
    Trap {
        exit: bool,
        action: Box<Runs>,
    },
}

impl Runs {
    pub(super) fn none() -> Self {
        Self::InTurn(Vec::new())
    }

    /// Without the parts that do nothing, such as `;` and words.
    fn in_turn(mut parts: Vec<Self>) -> Self {
        parts.retain(|part| !matches!(part, Self::InTurn(parts) if parts.is_empty()));
        match parts.len() {
            1 => parts.remove(0),
            _ => Self::InTurn(parts),
        }
    }
}

/// What the texts of one script share.
#[derive(Default)]
pub(super) struct Shell {
    bodies: RefCell<BTreeMap<String, Runs>>,
    /// The lines that start something.
    lines: RefCell<BTreeSet<usize>>,
    pub(super) traps: Cell<usize>,
    jobs: Cell<bool>,
    /// A part did not parse, so nothing can be said about the count.
    pub(super) unparsed: Cell<bool>,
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
        if let Runs::Wrapped(line) | Runs::Call(_, line) = &runs {
            let mut lines = self.script.context.shell.lines.borrow_mut();
            lines.insert(*line);
        }
        self.script.order.add(self.node, runs);
    }

    /// `xargs` starts its command over and over.
    pub(super) fn repeats(&self) {
        let mut started = self.script.order.started.borrow_mut();
        if let Some(runs) = started.remove(&self.node.id()) {
            let body = Box::new(Runs::InTurn(runs));
            let repeated = Runs::Repeated(Box::new(Runs::none()), body);
            started.insert(self.node.id(), vec![repeated]);
        }
    }
}
