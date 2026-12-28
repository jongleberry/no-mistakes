//! Scoped runtime `pipefail` state in one shell.

#[derive(Default)]
pub(super) struct PipefailShell {
    base: Option<bool>,
    scopes: Vec<PipefailScope>,
}

struct PipefailScope {
    start: usize,
    end: usize,
    value: bool,
}

impl PipefailShell {
    pub(super) fn expire_before(&mut self, position: usize) {
        while self
            .scopes
            .last()
            .is_some_and(|scope| scope.end <= position)
        {
            self.scopes.pop();
        }
    }

    pub(super) fn current(&self) -> Option<bool> {
        self.scopes.last().map(|scope| scope.value).or(self.base)
    }

    pub(super) fn write(&mut self, subshell: Option<(usize, usize)>, value: bool) {
        let Some((start, end)) = subshell else {
            self.base = Some(value);
            return;
        };
        match self.scopes.last_mut() {
            Some(scope) if scope.start == start && scope.end == end => scope.value = value,
            _ => self.scopes.push(PipefailScope { start, end, value }),
        }
    }
}
