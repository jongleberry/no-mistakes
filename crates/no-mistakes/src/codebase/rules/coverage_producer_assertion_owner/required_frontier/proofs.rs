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

impl Obligation {
    fn verdict(&self, verdicts: &[Verdict]) -> Verdict {
        self.members.iter().map(|&m| verdicts[m]).max().expect("nonempty obligation")
    }

    fn table_cap(&self, reach: &[Verdict], table_cap: &[Verdict]) -> Verdict {
        let ob_v = self.verdict(reach);
        if self.kind == ObligationKind::RequiredTable {
            return ob_v;
        }
        if ob_v == Verdict::Proven {
            return Verdict::Proven;
        }
        self.members
            .iter()
            .filter(|&&m| reach[m] == ob_v)
            .map(|&m| table_cap[m])
            .min()
            .unwrap_or(Verdict::Proven)
    }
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
    fn add_entry(&mut self, member: Option<NodeId>) -> usize {
        let proof = self.entries.len();
        self.entries.push(Proof {
            member,
            local_assert: Verdict::Unresolved,
            local_table: Verdict::Proven,
            obligations: Vec::new(),
        });
        proof
    }

    pub(super) fn add(&mut self, member: NodeId) -> usize {
        if self.entries.is_empty() {
            self.add_entry(None);
        }
        self.add_entry(Some(member))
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
        proof.local_table = if outcome.unresolved_members { Verdict::Unresolved } else { Verdict::Proven };
    }

    pub(super) fn finish(self, outcome: &mut Outcome) {
        if self.entries.is_empty() {
            return;
        }
        let valid = self.solve_verdicts();
        outcome.assertion = valid[0] == Verdict::Proven;
        self.collect_failures(&valid, outcome);
    }

    fn solve_verdicts(&self) -> Vec<Verdict> {
        let mut table_cap = vec![Verdict::Proven; self.entries.len()];
        loop {
            let reach = self.solve_reachability(&table_cap);
            let mut changed = false;
            for (id, entry) in self.entries.iter().enumerate() {
                let cap = entry
                    .obligations
                    .iter()
                    .fold(entry.local_table, |cap, ob| cap.min(ob.table_cap(&reach, &table_cap)));
                if cap < table_cap[id] {
                    table_cap[id] = cap;
                    changed = true;
                }
            }
            if !changed {
                return reach;
            }
        }
    }

    fn solve_reachability(&self, table_cap: &[Verdict]) -> Vec<Verdict> {
        let mut reach: Vec<_> = self
            .entries
            .iter()
            .zip(table_cap)
            .map(|(entry, &cap)| entry.local_assert.min(cap))
            .collect();
        // Recompute least fixed point from surviving local assertions so cycles
        // cannot retain evidence borrowed from a pruned invalid owner.
        loop {
            let mut changed = false;
            for (id, entry) in self.entries.iter().enumerate() {
                let next = entry
                    .obligations
                    .iter()
                    .flat_map(|ob| ob.members.iter().map(|&member| reach[member]))
                    .fold(reach[id], Verdict::max)
                    .min(table_cap[id]);
                if next > reach[id] {
                    reach[id] = next;
                    changed = true;
                }
            }
            if !changed {
                return reach;
            }
        }
    }

    fn collect_failures(&self, valid: &[Verdict], outcome: &mut Outcome) {
        let mut visited = vec![false; self.entries.len()];
        let mut stack = vec![0usize];
        visited[0] = true;
        while let Some(id) = stack.pop() {
            let entry = &self.entries[id];
            outcome.unresolved_members |= entry.local_table == Verdict::Unresolved;
            for ob in &entry.obligations {
                let ob_v = ob.verdict(valid);
                if ob_v == Verdict::Proven {
                    continue;
                }
                let required = ob.kind == ObligationKind::RequiredTable;
                outcome.unresolved_members |= required && ob_v == Verdict::Unresolved;
                for &member in &ob.members {
                    if required && ob_v == Verdict::Missing && !self.has_assertion(member, valid) {
                        outcome.missing_members.extend(self.entries[member].member.clone());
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
