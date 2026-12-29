use super::TxState;
use super::{BTreeSet, Effects, Violation};
use super::{ClosureCall, FindingKind, Rc, Scope};
impl Effects {
    pub(in super::super) fn finish(self) -> Vec<Violation> {
        let mut findings = self.direct.findings;
        self.budget.report(&mut findings);
        let mut pending = self.direct.helpers;
        let mut visited = BTreeSet::new();
        while let Some((line, id, uncertain)) = pending.pop() {
            if !visited.insert((line, id, uncertain.clone())) {
                continue;
            }
            let Some(body) = self.functions.get(&id) else {
                continue;
            };
            for (_, method, kind) in &body.findings {
                findings.push((line, *method, uncertain.as_ref().unwrap_or(kind).clone()));
            }
            pending.extend(body.helpers.iter().map(|(_, next, maybe)| {
                (line, *next, uncertain.as_ref().or(maybe.as_ref()).cloned())
            }));
        }
        findings.sort();
        findings.dedup();
        findings
    }
}

impl Effects {
    pub(in super::super) fn destination(&mut self, tx: TxState) -> Option<(TxState, &mut Calls)> {
        if tx.is_active() {
            Some((tx, &mut self.direct))
        } else {
            let out = self.functions.entry(self.current?).or_default();
            out.summarizing = true;
            Some((TxState::Definite, out))
        }
    }
}

#[derive(Default)]
pub(in super::super) struct Calls {
    pub(in super::super) initializing: Option<Rc<Scope>>,
    pub(in super::super) summarizing: bool,
    pub(in super::super) iterating: BTreeSet<u32>,
    pub(in super::super) iterations: usize,
    pub(in super::super) closures: Vec<ClosureCall>,
    pub(in super::super) findings: Vec<Violation>,
    pub(in super::super) helpers: Vec<(usize, u32, Option<FindingKind>)>,
}

impl Effects {
    pub(super) fn forward(
        &mut self,
        tx: TxState,
        id: u32,
        line: usize,
        uncertain: Option<FindingKind>,
    ) {
        let Some(body) = self.functions.remove(&id) else {
            return;
        };
        if let Some((_, out)) = self.destination(tx) {
            out.findings.extend(
                body.findings
                    .into_iter()
                    .map(|(_, method, kind)| (line, method, uncertain.clone().unwrap_or(kind))),
            );
            out.helpers.extend(
                body.helpers
                    .into_iter()
                    .map(|(_, next, maybe)| (line, next, uncertain.clone().or(maybe))),
            );
        }
    }
}
