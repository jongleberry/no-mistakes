//! Conditions and loops.

use super::{Count, Flow, Path, Runs};

impl Count<'_> {
    pub(super) fn branches(&mut self, clauses: &[(Runs, Runs)], rest: &Runs) -> Flow {
        let chosen = self.chosen;
        let mut before = Flow::UNIT;
        let mut options = Vec::new();
        let mut counts = false;
        for (condition, branch) in clauses {
            self.chosen = chosen;
            before = before.then(self.flow(condition));
            counts |= self.chosen && !chosen;
            options.push(self.option(chosen, before, branch, &mut counts));
        }
        options.push(self.option(chosen, before, rest, &mut counts));
        self.choose(chosen, &options, counts)
    }

    /// One branch. Its own first condition is free when this one is.
    fn option(&mut self, chosen: bool, before: Flow, branch: &Runs, counts: &mut bool) -> Flow {
        let seen = self.seen;
        self.chosen = chosen;
        self.branches += 1;
        let flow = before.then(self.flow(branch));
        self.branches -= 1;
        *counts |= self.seen > seen;
        flow
    }

    fn choose(&mut self, chosen: bool, options: &[Flow], counts: bool) -> Flow {
        if chosen && !self.possible {
            self.chosen = true;
            return Flow::least(options);
        }
        let any = options.iter().copied().fold(Flow::NONE, Flow::either);
        self.chosen = counts || any.leaves(self.inside > 0);
        any
    }

    pub(super) fn list(&mut self, first: &Runs, rest: &[(bool, Runs)], test: bool) -> Flow {
        let first = self.flow(first);
        self.branches += usize::from(test);
        let flow = self.rest(first, rest, test);
        self.branches -= usize::from(test);
        flow
    }

    fn rest(&mut self, first: Flow, rest: &[(bool, Runs)], test: bool) -> Flow {
        if test && self.chosen && !self.possible {
            return rest.iter().fold(first, |flow, (_, part)| {
                let part = self.flow(part);
                flow.then(Flow::least(&[Flow::UNIT, part]))
            });
        }
        let seen = self.seen;
        let (mut passed, mut failed) = (first, first);
        for (and, part) in rest {
            let part = self.flow(part);
            if *and {
                passed = passed.then(part);
                failed = failed.either(passed);
            } else {
                failed = failed.then(part);
                passed = passed.either(failed);
            }
        }
        let any = passed.either(failed);
        self.chosen |= test && (self.seen > seen || any.leaves(self.inside > 0));
        any
    }

    pub(super) fn times(&mut self, rounds: usize, body: &Runs) -> Flow {
        self.inside += 1;
        let first = self.flow(body).round();
        // Its conditions may decide otherwise in a later round.
        let later = self.flow(body).round();
        self.inside -= 1;
        let mut before = Path::UNIT;
        let mut out = Flow::NONE;
        for round in 0..rounds {
            let (next, leaves) = if round == 0 { first } else { later };
            out = out.either(leaves.after(before));
            before = before.then(next);
            if before.is_none() {
                break;
            }
        }
        out.either(Flow::on(before))
    }

    pub(super) fn repeated(&mut self, condition: &Runs, body: &Runs) -> Flow {
        self.inside += 1;
        let condition = self.flow(condition);
        let chosen = self.chosen;
        let seen = self.seen;
        self.branches += 1;
        let body = self.flow(body);
        self.branches -= 1;
        self.inside -= 1;
        if self.possible {
            let (next, leaves) = condition.then(body).round();
            let rounds = next.repeated();
            return leaves.after(rounds).either(condition.after(rounds));
        }
        // One round or none.
        let (next, leaves) = body.round();
        let once = leaves.either(Flow::on(next));
        let any = self.choose(chosen, &[Flow::UNIT, once], self.seen > seen);
        condition.then(any)
    }
}
