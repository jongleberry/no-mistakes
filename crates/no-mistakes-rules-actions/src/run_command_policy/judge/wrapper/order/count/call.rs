//! Calls of functions.

use super::{Count, Flow};

impl Count<'_> {
    pub(super) fn call(&mut self, name: &str, line: usize) -> Flow {
        if self.calls.iter().any(|call| call == name) {
            return self.uncounted();
        }
        let bodies = self.shell.bodies.borrow();
        let Some(body) = bodies.get(name) else {
            return Flow::UNIT;
        };
        let (silent, until, chosen) = (self.silent, self.until, self.chosen);
        // The call is what goes over the limit, not a line of the function.
        self.silent |= line > until;
        self.until = usize::MAX;
        // A condition around the call may exclude one in the function.
        self.chosen |= self.branches > 0 && !self.possible;
        self.inside += 1;
        self.calls.push(name.to_string());
        let flow = self.flow(body);
        self.calls.pop();
        self.inside -= 1;
        if self.branches > 0 {
            self.chosen = chosen;
        }
        (self.silent, self.until) = (silent, until);
        flow.called()
    }
}
