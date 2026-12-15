use std::collections::BTreeSet;
#[path = "proofs/solve.rs"]
mod solve;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Verdict {
    Missing,
    Unresolved,
    Proven,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ObligationKind {
    RequiredTable,
    DirectContracts,
}

struct Obligation {
    kind: ObligationKind,
    members: Vec<usize>,
}

impl Obligation {
    fn verdict(&self, verdicts: &[Verdict]) -> Verdict {
        self.members
            .iter()
            .map(|&m| verdicts[m])
            .max()
            .expect("nonempty obligation")
    }
}

struct Proof<N> {
    member: Option<N>,
    local_assert: Verdict,
    local_table: Verdict,
    obligations: Vec<Obligation>,
}

pub struct Observation {
    pub assertion: bool,
    pub unresolved_members: bool,
    pub uncertain: bool,
}

pub struct MemberProofs<N> {
    entries: Vec<Proof<N>>,
    pub current: usize,
}

impl<N> Default for MemberProofs<N> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            current: 0,
        }
    }
}

impl<N: Clone + Ord> MemberProofs<N> {
    fn add_entry(&mut self, member: Option<N>) -> usize {
        let proof = self.entries.len();
        self.entries.push(Proof {
            member,
            local_assert: Verdict::Unresolved,
            local_table: Verdict::Proven,
            obligations: Vec::new(),
        });
        proof
    }

    pub fn add(&mut self, member: N) -> usize {
        if self.entries.is_empty() {
            self.add_entry(None);
        }
        self.add_entry(Some(member))
    }

    pub fn require(&mut self, proof: usize) {
        self.require_group(ObligationKind::RequiredTable, vec![proof]);
    }

    pub fn require_group(&mut self, kind: ObligationKind, members: Vec<usize>) {
        self.entries[self.current]
            .obligations
            .push(Obligation { kind, members });
    }

    pub fn record(&mut self, outcome: &Observation) {
        let Some(proof) = self.entries.get_mut(self.current) else {
            return;
        };
        proof.local_assert = if outcome.assertion {
            Verdict::Proven
        } else if outcome.unresolved_members || outcome.uncertain {
            Verdict::Unresolved
        } else {
            Verdict::Missing
        };
        proof.local_table = if outcome.unresolved_members {
            Verdict::Unresolved
        } else {
            Verdict::Proven
        };
    }

    pub fn finish(self, assertion: &mut bool, unresolved: &mut bool, missing: &mut BTreeSet<N>) {
        if self.entries.is_empty() {
            return;
        }
        let valid = self.solve_verdicts();
        *assertion = valid[0] == Verdict::Proven;
        self.collect_failures(&valid, unresolved, missing);
    }

    fn collect_failures(
        &self,
        valid: &[Verdict],
        unresolved: &mut bool,
        missing: &mut BTreeSet<N>,
    ) {
        let mut visited = vec![false; self.entries.len()];
        let mut stack = vec![0usize];
        visited[0] = true;
        while let Some(id) = stack.pop() {
            let entry = &self.entries[id];
            *unresolved |= entry.local_table == Verdict::Unresolved;
            for ob in &entry.obligations {
                let ob_v = ob.verdict(valid);
                if ob_v == Verdict::Proven {
                    continue;
                }
                let required = ob.kind == ObligationKind::RequiredTable;
                *unresolved |= required && ob_v == Verdict::Unresolved;
                for &member in &ob.members {
                    if required && ob_v == Verdict::Missing && !self.has_assertion(member, valid) {
                        missing.extend(self.entries[member].member.clone());
                    }
                    if (ob_v == Verdict::Missing || valid[member] == Verdict::Unresolved)
                        && !visited[member]
                    {
                        visited[member] = true;
                        stack.push(member);
                    }
                }
            }
        }
    }

    fn has_assertion(&self, id: usize, valid: &[Verdict]) -> bool {
        self.entries[id].local_assert == Verdict::Proven
            || self.entries[id]
                .obligations
                .iter()
                .flat_map(|ob| ob.members.iter())
                .any(|&member| valid[member] == Verdict::Proven)
    }
}

#[cfg(test)]
#[path = "proofs/tests.rs"]
mod tests;
