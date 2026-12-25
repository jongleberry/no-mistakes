//! Functions, subshells, conditions and loops.

use super::super::{Falls, Runs};
use super::{join, State, Walk};

impl Walk<'_> {
    pub(super) fn function(&mut self, name: &str, line: usize, state: State) -> Option<State> {
        if self.calls.iter().any(|call| call == name) {
            self.recursive.push(name.to_string());
            return Some(state);
        }
        let shell = self.shell;
        let bodies = shell.bodies.borrow();
        let Some(bodies) = bodies.get(name) else {
            return Some(state);
        };
        let (call, doubt, seen) = (self.call, self.doubt, self.seen);
        let returned = self.returned.take();
        let loops = std::mem::take(&mut self.loops);
        let line = *self.call.get_or_insert(line);
        self.doubt |= bodies.len() > 1;
        self.calls.push(name.to_string());
        let mut after = None;
        for body in bodies {
            let end = self.runs(body, state);
            after = join(after, end);
        }
        self.calls.pop();
        (self.call, self.doubt, self.loops) = (call, doubt, loops);
        after = join(after, std::mem::replace(&mut self.returned, returned));
        let calls = self.recursive.len();
        self.recursive.retain(|recursive| recursive != name);
        if self.recursive.len() < calls && self.seen > seen {
            self.unsure.get_or_insert(line);
            after = after.map(State::unbounded);
        }
        after
    }

    /// The state at the end of a shell that starts here.
    pub(super) fn subshell(&mut self, body: &Runs, state: State) -> State {
        let state = state.shell();
        let loops = std::mem::take(&mut self.loops);
        let (returned, exited) = (self.returned.take(), self.exited.take());
        let end = self.runs(body, state);
        self.loops = loops;
        let returned = std::mem::replace(&mut self.returned, returned);
        let exited = std::mem::replace(&mut self.exited, exited);
        join(end, join(returned, exited)).unwrap_or(state)
    }

    /// `break` or `continue` out of this many loops, or 0 when it is not known.
    pub(super) fn jump(&mut self, way: usize, levels: usize, state: State) -> Option<State> {
        let depth = self.loops.len();
        if depth == 0 {
            // Bash says "only meaningful in a loop" and goes on.
            return Some(state);
        }
        if levels == 0 {
            for ways in self.loops.iter_mut().flatten() {
                *ways = join(*ways, Some(state.doubted()));
            }
        } else {
            let way = &mut self.loops[depth.saturating_sub(levels)][way];
            *way = join(*way, Some(state));
        }
        None
    }

    /// One branch runs. `;&` runs the next one too, and `;;&` may run any later.
    pub(super) fn branches(&mut self, branches: &[(Runs, Falls)], state: State) -> Option<State> {
        let mut after = None;
        let mut next = None;
        let mut later = None;
        for (branch, falls) in branches {
            let before = join(join(next, later), Some(state));
            let end = before.and_then(|state| self.runs(branch, state));
            after = join(after, end);
            next = end.filter(|_| matches!(falls, Falls::Next));
            later = join(later, end.filter(|_| matches!(falls, Falls::Later)));
        }
        after
    }

    /// `a && b || c`: each operand runs after the ones before it passed or
    /// failed, and both may happen.
    pub(super) fn list(
        &mut self,
        first: &Runs,
        rest: &[(bool, Runs)],
        state: State,
    ) -> Option<State> {
        let first = self.runs(first, state);
        let (mut passed, mut failed) = (first, first);
        for (and, part) in rest {
            let before = if *and { passed } else { failed };
            let end = before.and_then(|state| self.runs(part, state));
            if *and {
                (passed, failed) = (end, join(failed, end));
            } else {
                (passed, failed) = (join(passed, end), end);
            }
        }
        join(passed, failed)
    }

    /// One round: the state at its end, and after `break`.
    fn round(&mut self, body: &Runs, state: State) -> (Option<State>, Option<State>) {
        self.loops.push([None, None]);
        let end = self.runs(body, state);
        let [broken, next] = self.loops.pop().unwrap_or_default();
        (join(end, next), broken)
    }

    pub(super) fn times(&mut self, rounds: usize, body: &Runs, state: State) -> Option<State> {
        let mut head = state;
        let mut out = None;
        for _ in 0..rounds {
            let (next, broken) = self.round(body, head);
            out = join(out, broken);
            let Some(next) = next else {
                return out;
            };
            // Every later round is the same.
            if next == head {
                break;
            }
            head = next;
        }
        join(out, Some(head))
    }

    /// Any number of rounds, or none.
    pub(super) fn repeated(
        &mut self,
        condition: &Runs,
        body: &Runs,
        state: State,
    ) -> Option<State> {
        let mut head = state;
        let mut out;
        let mut first = true;
        loop {
            let ready = self.runs(condition, head);
            let (next, broken) = ready.map_or((None, None), |state| self.round(body, state));
            out = join(ready, broken);
            let Some(joined) = join(Some(head), next).filter(|joined| *joined != head) else {
                return out;
            };
            head = if first { joined } else { joined.endless(head) };
            first = false;
        }
    }
}
