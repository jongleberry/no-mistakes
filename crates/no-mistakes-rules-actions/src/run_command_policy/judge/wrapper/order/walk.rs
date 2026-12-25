//! Walks a script once, in the order Bash runs it. Before each command it knows
//! the fewest and the most wrapped commands that ran in turn. Conditions are not
//! read: either way may be taken.

use super::{Runs, Shell};
use crate::run_command_policy::judge::{Hit, HitKind};
use crate::run_command_policy::options::CompiledWrapper;
use state::{join, State};

mod compound;
mod state;

/// Bounds functions that call each other over and over.
const MOST_PARTS: usize = 100_000;

struct Walk<'a> {
    shell: &'a Shell,
    max: usize,
    /// The first command that surely goes over the limit, by line.
    over: Option<usize>,
    /// The first one that may.
    unsure: Option<usize>,
    /// Nothing in the current part is sure to run as often as it is walked.
    doubt: bool,
    /// The outermost call around the current part. A result names its line.
    call: Option<usize>,
    calls: Vec<String>,
    /// Functions that call themselves.
    recursive: Vec<String>,
    /// Where `break` and `continue` lead, for each loop around the current part.
    loops: Vec<[Option<State>; 2]>,
    returned: Option<State>,
    exited: Option<State>,
    /// Wrapped commands walked, and parts of any kind.
    seen: usize,
    parts: usize,
}

impl Shell {
    /// A hit on the first command over the limit of a step, if it has one.
    pub(in super::super) fn over(&self, runs: &Runs, wrapper: &CompiledWrapper) -> Option<Hit> {
        let max = wrapper.max_per_step.filter(|_| !self.unparsed.get())?;
        let mut walk = Walk {
            shell: self,
            max,
            over: None,
            unsure: None,
            doubt: false,
            call: None,
            calls: Vec::new(),
            recursive: Vec::new(),
            loops: Vec::new(),
            returned: None,
            exited: None,
            seen: 0,
            parts: 0,
        };
        walk.runs(runs, State::default());
        Some(Hit {
            line: walk.over.or(walk.unsure)?,
            kind: HitKind::OverLimit {
                wrapper: wrapper.command.clone(),
                max,
                certain: walk.over.is_some(),
            },
        })
    }
}

impl Walk<'_> {
    /// The state after `runs`, or `None` when nothing runs after it.
    fn runs(&mut self, runs: &Runs, state: State) -> Option<State> {
        self.parts += 1;
        if self.over.is_some() {
            return None;
        }
        if self.parts > MOST_PARTS {
            self.unsure.get_or_insert(self.call.unwrap_or(1));
            return None;
        }
        match runs {
            Runs::Wrapped(line) => Some(self.wrapped(*line, state)),
            Runs::Call(name, line) => self.function(name, *line, state),
            Runs::Exit => {
                self.exited = join(self.exited, Some(state));
                None
            }
            Runs::Return => {
                self.returned = join(self.returned, Some(state));
                None
            }
            Runs::Break(levels) => self.jump(0, *levels, state),
            Runs::Continue(levels) => self.jump(1, *levels, state),
            Runs::Wait { all } => Some(state.waited(*all)),
            Runs::InTurn(parts) => parts
                .iter()
                .try_fold(state, |state, part| self.runs(part, state)),
            Runs::Subshell(body) => Some(state.after_shell(self.subshell(body, state))),
            Runs::Background(body) => Some(state.with_job(self.subshell(body, state))),
            Runs::Beside(main, others) => {
                let main = self.runs(main, state);
                let others: Vec<State> = others
                    .iter()
                    .map(|other| self.subshell(other, state))
                    .collect();
                others
                    .into_iter()
                    .fold(main, |main, other| Some(main?.beside(other)))
            }
            Runs::Branches(branches) => self.branches(branches, state),
            Runs::List(first, rest) => self.list(first, rest, state),
            Runs::Times(rounds, body) => self.times(*rounds, body, state),
            Runs::Repeated(condition, body) => self.repeated(condition, body, state),
            Runs::Trap { exit, action } => {
                // Another `trap` may replace this one, a job may outlast it, `exec`
                // may skip it, and a loop or function may set it more than once.
                let again = !self.loops.is_empty() || !self.calls.is_empty();
                let shell = self.shell;
                let skipped = shell.jobs.get() || shell.execs.get();
                let sure = *exit && shell.traps.get() == 1 && !skipped && !again;
                // It runs at the end, which adds as much as running it here.
                let doubt = self.doubt;
                self.doubt |= !sure;
                let after = state.after_shell(self.subshell(action, state));
                self.doubt = doubt;
                join(Some(after), (!sure).then_some(state))
            }
        }
    }

    fn wrapped(&mut self, line: usize, state: State) -> State {
        self.seen += 1;
        let state = state.next();
        let line = self.call.unwrap_or(line);
        if state.fewest > self.max && !self.doubt {
            self.over = Some(line);
        } else if state.most > self.max {
            self.unsure.get_or_insert(line);
        }
        state
    }
}
