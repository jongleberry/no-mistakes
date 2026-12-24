//! Counts the wrapped commands on the longest path through a script.
//!
//! Conditions can exclude each other: `[ "$X" = a ]` and `[ "$X" != a ]` never
//! hold together. So a certain path may choose at one condition only. At every
//! later one, it takes what holds whatever the condition decides.

use super::flow::Flow;
use super::path::Path;
use super::{Counts, Runs, Shell};

mod call;
mod choice;

/// Bounds functions that call each other over and over.
const MOST_PARTS: usize = 20_000;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Reading {
    Least,
    Certain,
    Possible,
}

pub(super) struct Count<'a> {
    shell: &'a Shell,
    possible: bool,
    /// Commands after this line do not count.
    until: usize,
    silent: bool,
    /// A condition has been chosen, so later ones may depend on it.
    chosen: bool,
    /// Conditions around the current part.
    branches: usize,
    /// Loops, functions and subshells around the current part.
    inside: usize,
    /// Wrapped commands seen, to tell whether a branch holds one.
    seen: usize,
    calls: Vec<String>,
    recursive: bool,
    parts: usize,
}

impl<'a> Count<'a> {
    pub(super) fn new(shell: &'a Shell, reading: Reading, until: usize) -> Self {
        Self {
            shell,
            possible: reading == Reading::Possible,
            until,
            silent: false,
            chosen: reading == Reading::Least,
            branches: 0,
            inside: 0,
            seen: 0,
            calls: Vec::new(),
            recursive: false,
            parts: 0,
        }
    }

    pub(super) fn total(mut self, runs: &Runs) -> usize {
        self.flow(runs).ended().total()
    }

    pub(super) fn nested(mut self, runs: &Runs) -> usize {
        self.inside = 1;
        self.total(runs)
    }

    fn flow(&mut self, runs: &Runs) -> Flow {
        self.parts += 1;
        if self.parts > MOST_PARTS {
            return self.uncounted();
        }
        match runs {
            Runs::Wrapped(counts, line) => self.wrapped(*counts, *line),
            Runs::Call(name, line) => self.call(name, *line),
            Runs::Jump(jump) => Flow::jump(*jump),
            Runs::AnyJump if self.possible => Flow::ANY,
            Runs::AnyJump => Flow::STOP,
            Runs::Wait { all: true } => Flow::on(Path::WAIT),
            Runs::Wait { .. } if self.possible => Flow::on(Path::WAIT_SOME),
            Runs::Wait { .. } => Flow::UNIT,
            Runs::InTurn(parts) => self.in_turn(parts),
            Runs::Subshell(body) => Flow::on(self.apart(body)),
            Runs::Background(body) => Flow::on(self.apart(body).in_background()),
            Runs::Beside(main, others) => {
                let main = self.flow(main);
                others
                    .iter()
                    .fold(main, |main, other| main.beside(self.apart(other)))
            }
            Runs::Branches(clauses, rest) => self.branches(clauses, rest),
            Runs::List { first, rest, test } => self.list(first, rest, *test),
            Runs::Times(rounds, body) => self.times(*rounds, body),
            Runs::Repeated(condition, body) => self.repeated(condition, body),
            Runs::Trap { exit, action } => {
                // Another `trap` may replace this one, and a job may outlast it.
                let last = self.shell.traps.get() == 1 && !self.shell.jobs.get();
                if self.possible || (*exit && last) {
                    Flow::on(self.apart(action))
                } else {
                    Flow::UNIT
                }
            }
        }
    }

    fn uncounted(&self) -> Flow {
        match (self.possible, self.silent) {
            (true, false) => Flow::on(Path::commands(usize::MAX)),
            (true, true) => Flow::ANY,
            (false, _) => Flow::STOP,
        }
    }

    fn wrapped(&mut self, counts: Counts, line: usize) -> Flow {
        self.seen += usize::from(counts.possible > 0);
        let count = if self.possible {
            counts.possible
        } else if self.chosen || self.branches > 0 {
            counts.least
        } else {
            self.chosen = counts.least < counts.certain;
            counts.certain
        };
        if self.silent || line > self.until {
            return Flow::UNIT;
        }
        Flow::on(Path::commands(count))
    }

    fn in_turn(&mut self, parts: &[Runs]) -> Flow {
        let mut flow = Flow::UNIT;
        for part in parts {
            // Nothing runs after `exit`.
            if flow.on.is_none() {
                break;
            }
            flow = flow.then(self.flow(part));
        }
        flow
    }

    fn apart(&mut self, body: &Runs) -> Path {
        self.inside += 1;
        let flow = self.flow(body);
        self.inside -= 1;
        flow.ended().apart(self.possible)
    }
}
