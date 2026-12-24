//! Calls of functions.

use super::{Count, Flow};

impl Count<'_> {
    pub(super) fn call(&mut self, name: &str, line: usize) -> Flow {
        if self.calls.iter().any(|call| call == name) {
            self.recursive = true;
            return if self.possible {
                Flow::UNIT
            } else {
                Flow::STOP
            };
        }
        let bodies = self.shell.bodies.borrow();
        let Some(bodies) = bodies.get(name) else {
            return Flow::UNIT;
        };
        let (silent, until, seen) = (self.silent, self.until, self.seen);
        // The call is what goes over the limit, not a line of the function.
        self.silent |= line > until;
        self.until = usize::MAX;
        self.inside += 1;
        self.calls.push(name.to_string());
        // A condition around the call may exclude one in the function.
        let chosen = self.chosen;
        self.chosen |= self.branches > 0 && !self.possible;
        let options: Vec<Flow> = bodies.iter().map(|body| self.flow(body)).collect();
        if self.branches > 0 {
            self.chosen = chosen;
        }
        self.calls.pop();
        self.inside -= 1;
        let endless = std::mem::take(&mut self.recursive) && self.possible && self.seen > seen;
        let flow = if endless {
            self.uncounted()
        } else {
            self.one_of(&options)
        };
        (self.silent, self.until) = (silent, until);
        flow.called()
    }

    /// Which definition of a function holds is not followed.
    fn one_of(&self, options: &[Flow]) -> Flow {
        match options {
            [only] => *only,
            _ if self.possible => options.iter().copied().fold(Flow::NONE, Flow::either),
            _ => {
                let called: Vec<Flow> = options.iter().map(|option| option.called()).collect();
                Flow::least(&called)
            }
        }
    }
}
