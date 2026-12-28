//! Per-shell termination state with nested subshell scopes.

use super::Reachability;

pub(super) struct ShellTermination {
    base: Reachability,
    subshells: Vec<SubshellTermination>,
}

struct SubshellTermination {
    start: usize,
    end: usize,
    reachability: Reachability,
}

impl Default for ShellTermination {
    fn default() -> Self {
        Self {
            base: Reachability::Reachable,
            subshells: Vec::new(),
        }
    }
}

impl ShellTermination {
    pub(super) fn expire_before(&mut self, position: usize) {
        while self
            .subshells
            .last()
            .is_some_and(|scope| scope.end <= position)
        {
            self.subshells.pop();
        }
    }

    pub(super) fn current(&self) -> Reachability {
        self.subshells
            .last()
            .map_or(self.base, |scope| scope.reachability.max(self.base))
    }

    pub(super) fn write(&mut self, subshell: Option<(usize, usize)>, reachability: Reachability) {
        let Some((start, end)) = subshell else {
            self.base = self.base.max(reachability);
            return;
        };
        let inherited = self.current().max(reachability);
        match self.subshells.last_mut() {
            Some(scope) if scope.start == start && scope.end == end => {
                scope.reachability = scope.reachability.max(inherited);
            }
            _ => self.subshells.push(SubshellTermination {
                start,
                end,
                reachability: inherited,
            }),
        }
    }
}
