use super::*;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Verdict {
    Missing,
    Unresolved,
    Proven,
}

struct Proof {
    member: Option<NodeId>,
    callers: Vec<usize>,
    verdict: Verdict,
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
                callers: Vec::new(),
                verdict: Verdict::Unresolved,
            });
        }
        let proof = self.entries.len();
        self.entries.push(Proof {
            member: Some(member),
            callers: Vec::new(),
            verdict: Verdict::Unresolved,
        });
        proof
    }

    pub(super) fn require(&mut self, proof: usize) {
        self.entries[proof].callers.push(self.current);
    }

    pub(super) fn record(&mut self, outcome: &Outcome) {
        let Some(proof) = self.entries.get_mut(self.current) else {
            return;
        };
        proof.verdict = if outcome.assertion {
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
    }

    pub(super) fn finish(mut self, outcome: &mut Outcome) {
        if self.entries.is_empty() {
            return;
        }
        // A scheduled dependency can only contribute assertion evidence if a
        // reached proof found an assertion. A cycle alone contributes nothing.
        let mut pending: Vec<_> = self
            .entries
            .iter()
            .enumerate()
            .filter_map(|(id, proof)| (proof.verdict != Verdict::Missing).then_some(id))
            .collect();
        while let Some(id) = pending.pop() {
            let Proof {
                callers, verdict, ..
            } = &mut self.entries[id];
            let verdict = *verdict;
            // A proof can gain evidence twice. Keep its callers for a later
            // upgrade from unresolved to proven.
            let callers = std::mem::take(callers);
            for &caller in &callers {
                if self.entries[caller].verdict < verdict {
                    self.entries[caller].verdict = verdict;
                    pending.push(caller);
                }
            }
            self.entries[id].callers = callers;
        }
        outcome.assertion = self.entries[0].verdict == Verdict::Proven;
        for proof in self.entries.into_iter().skip(1) {
            match proof.verdict {
                Verdict::Missing => {
                    outcome.missing_members.extend(proof.member);
                }
                Verdict::Unresolved => outcome.unresolved_members = true,
                Verdict::Proven => {}
            }
        }
    }
}
