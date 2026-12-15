use super::{MemberProofs, Obligation, ObligationKind, Proof, Verdict};

impl<N> MemberProofs<N> {
    pub(super) fn solve_verdicts(&self) -> Vec<Verdict> {
        let (reach_alive, cap_alive) = self.solve_phase(
            vec![true; self.entries.len()],
            |e| e.local_assert >= Verdict::Unresolved,
            |ob, cap| ob.members.iter().all(|&m| cap[m]),
        );
        let proven_cap: Vec<_> = self
            .entries
            .iter()
            .enumerate()
            .map(|(id, e)| cap_alive[id] && e.local_table == Verdict::Proven)
            .collect();
        let (reach_proven, _) = self.solve_phase(
            proven_cap,
            |e| e.local_assert == Verdict::Proven,
            |ob, cap| {
                ob.members
                    .iter()
                    .filter(|&&m| reach_alive[m])
                    .all(|&m| cap[m])
            },
        );
        reach_alive
            .into_iter()
            .zip(reach_proven)
            .map(|(alive, proven)| match (proven, alive) {
                (true, _) => Verdict::Proven,
                (false, true) => Verdict::Unresolved,
                (false, false) => Verdict::Missing,
            })
            .collect()
    }

    fn solve_phase(
        &self,
        mut cap: Vec<bool>,
        seed: impl Fn(&Proof<N>) -> bool,
        direct_uncapped: impl Fn(&Obligation, &[bool]) -> bool,
    ) -> (Vec<bool>, Vec<bool>) {
        loop {
            let reach = self.solve_reach(&cap, &seed);
            let mut changed = false;
            for (id, entry) in self.entries.iter().enumerate() {
                if cap[id]
                    && !entry.obligations.iter().all(|ob| match ob.kind {
                        ObligationKind::RequiredTable => ob.members.iter().any(|&m| reach[m]),
                        ObligationKind::DirectContracts => {
                            ob.members.iter().any(|&m| reach[m]) || direct_uncapped(ob, &cap)
                        }
                    })
                {
                    cap[id] = false;
                    changed = true;
                }
            }
            if !changed {
                return (reach, cap);
            }
        }
    }

    fn solve_reach(&self, cap: &[bool], seed: impl Fn(&Proof<N>) -> bool) -> Vec<bool> {
        let mut reach: Vec<_> = self
            .entries
            .iter()
            .zip(cap)
            .map(|(entry, &allowed)| allowed && seed(entry))
            .collect();
        // Recompute least fixed point from surviving local assertions so cycles
        // cannot retain evidence borrowed from a pruned invalid owner.
        loop {
            let mut changed = false;
            for (id, entry) in self.entries.iter().enumerate() {
                if !reach[id]
                    && cap[id]
                    && entry
                        .obligations
                        .iter()
                        .flat_map(|ob| ob.members.iter())
                        .any(|&member| reach[member])
                {
                    reach[id] = true;
                    changed = true;
                }
            }
            if !changed {
                return reach;
            }
        }
    }
}
