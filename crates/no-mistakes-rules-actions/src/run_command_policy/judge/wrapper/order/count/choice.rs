//! Conditions and loops.

use super::{Count, Flow, Path, Runs};

impl Count<'_> {
    pub(super) fn branches(&mut self, condition: &Runs, test: bool, branches: &[Runs]) -> Flow {
        let condition = self.flow(condition);
        let (chosen, seen) = (self.chosen, self.seen);
        let mut decided = chosen;
        self.branches += usize::from(test);
        let mut options = Vec::new();
        for branch in branches {
            // The first condition in a branch is free when this one is.
            self.chosen = chosen;
            options.push(self.flow(branch));
            decided |= self.chosen;
        }
        self.branches -= usize::from(test);
        let one = if test {
            self.choose(chosen, &options, self.seen > seen)
        } else {
            // A later condition may ask which branch ran.
            self.chosen = decided || self.seen > seen;
            options.into_iter().fold(Flow::NONE, Flow::either)
        };
        condition.then(one)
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
        // A later condition may ask in which round the loop ended.
        self.chosen |= !later.1.on.is_none();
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
