use super::{Effects, FindingKind, Violation};

// Acyclic helpers can still expand exponentially when each calls two more.
// Bound both the total replays for one source and the Rust call stack.
const MAX_EXPANSIONS: usize = 1024;
const MAX_DEPTH: usize = 24;

#[derive(Default)]
pub(super) struct Budget {
    visits: usize,
    exhausted: Option<usize>,
}

impl Budget {
    pub(super) fn report(&self, findings: &mut Vec<Violation>) {
        if let Some(line) = self.exhausted {
            findings.push((line, "", FindingKind::UnanalyzableLimit));
        }
    }

    pub(super) fn enter(&mut self, line: usize, depth: usize) -> bool {
        if self.visits >= MAX_EXPANSIONS || depth >= MAX_DEPTH || self.exhausted.is_some() {
            self.exhausted.get_or_insert(line);
            return false;
        }
        self.visits += 1;
        true
    }
}

impl Effects {
    pub(in super::super) fn stopped(&self) -> bool {
        self.budget.exhausted.is_some()
    }
}
