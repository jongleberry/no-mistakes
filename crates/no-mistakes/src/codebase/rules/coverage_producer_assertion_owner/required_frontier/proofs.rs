use super::*;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Verdict {
    Missing,
    Unresolved,
    Proven,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum ObligationKind {
    RequiredTable,
    DirectContracts,
}

struct Obligation {
    kind: ObligationKind,
    members: Vec<usize>,
}

struct Proof {
    member: Option<NodeId>,
    local_assert: Verdict,
    local_table: Verdict,
    obligations: Vec<Obligation>,
}

#[derive(Default)]
pub(super) struct MemberProofs {
    entries: Vec<Proof>,
    pub(super) current: usize,
}

impl MemberProofs {
    pub(super) fn add(&mut self, member: NodeId) -> usize {
        if self.entries.is_empty() {
            self.entries.push(Proof {
                member: None,
                local_assert: Verdict::Unresolved,
                local_table: Verdict::Proven,
                obligations: Vec::new(),
            });
        }
        let proof = self.entries.len();
        self.entries.push(Proof {
            member: Some(member),
            local_assert: Verdict::Unresolved,
            local_table: Verdict::Proven,
            obligations: Vec::new(),
        });
        proof
    }

    pub(super) fn require(&mut self, proof: usize) {
        self.require_group(ObligationKind::RequiredTable, vec![proof]);
    }

    pub(super) fn require_group(&mut self, kind: ObligationKind, members: Vec<usize>) {
        self.entries[self.current]
            .obligations
            .push(Obligation { kind, members });
    }

    pub(super) fn record(&mut self, outcome: &Outcome) {
        let Some(proof) = self.entries.get_mut(self.current) else {
            return;
        };
        proof.local_assert = if outcome.assertion {
            Verdict::Proven
        } else if outcome.unresolved_members
            || outcome.uncertain_from_memo
            || !outcome.causes.is_empty()
            || !outcome.source_failures.is_empty()
        {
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

    pub(super) fn finish(self, outcome: &mut Outcome) {
        if self.entries.is_empty() {
            return;
        }
        let (asserted, valid) = self.solve_verdicts();
        outcome.assertion = valid[0] == Verdict::Proven;
        self.collect_failures(&asserted, &valid, outcome);
    }

    fn solve_verdicts(&self) -> (Vec<Verdict>, Vec<Verdict>) {
        let mut asserted: Vec<_> = self.entries.iter().map(|entry| entry.local_assert).collect();
        // Phase 1: least fixed point for assertion reachability (cycles alone prove nothing).
        loop {
            let mut changed = false;
            for (id, entry) in self.entries.iter().enumerate() {
                let next = entry
                    .obligations
                    .iter()
                    .flat_map(|ob| ob.members.iter().map(|&member| asserted[member]))
                    .fold(asserted[id], Verdict::max);
                if next > asserted[id] {
                    asserted[id] = next;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        // Phase 2: greatest fixed point enforcing required tables without letting
        // a failing alternative override a sibling owner that proves the obligation.
        let mut valid = asserted.clone();
        loop {
            let mut changed = false;
            for (id, entry) in self.entries.iter().enumerate() {
                let mut assert_v = entry.local_assert;
                let mut table_v = entry.local_table;
                for ob in &entry.obligations {
                    let ob_v = ob
                        .members
                        .iter()
                        .map(|&member| valid[member])
                        .max()
                        .expect("nonempty obligation");
                    assert_v = assert_v.max(ob_v);
                    if ob.kind == ObligationKind::RequiredTable {
                        table_v = table_v.min(ob_v);
                    }
                }
                let next = valid[id].min(assert_v.min(table_v));
                if next < valid[id] {
                    valid[id] = next;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        (asserted, valid)
    }

    fn collect_failures(&self, asserted: &[Verdict], valid: &[Verdict], outcome: &mut Outcome) {
        let mut visited = vec![false; self.entries.len()];
        let mut stack = vec![0usize];
        visited[0] = true;
        while let Some(id) = stack.pop() {
            let entry = &self.entries[id];
            if entry.local_table == Verdict::Unresolved {
                outcome.unresolved_members = true;
            }
            for ob in &entry.obligations {
                let ob_v = ob
                    .members
                    .iter()
                    .map(|&member| valid[member])
                    .max()
                    .expect("nonempty obligation");
                if ob_v == Verdict::Proven {
                    continue;
                }
                let required = ob.kind == ObligationKind::RequiredTable;
                if !required && valid[id] == Verdict::Proven {
                    continue;
                }
                if required && ob_v == Verdict::Unresolved {
                    outcome.unresolved_members = true;
                }
                for &member in &ob.members {
                    if required && ob_v == Verdict::Missing && asserted[member] == Verdict::Missing {
                        outcome
                            .missing_members
                            .extend(self.entries[member].member.clone());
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
}
