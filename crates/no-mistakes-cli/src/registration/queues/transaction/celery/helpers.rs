//! Record each synchronous helper's immediate effects once. Only an executed
//! call inside a transaction reaches them, never a reference passed as a callback.
use super::{calls::FindingKind, scope::TxState, walk::Violation};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Calls {
    pub(super) findings: Vec<Violation>,
    pub(super) helpers: Vec<(usize, u32, Option<FindingKind>)>,
}

#[derive(Default)]
pub(super) struct Effects {
    pub(super) current: Option<u32>,
    direct: Calls,
    functions: BTreeMap<u32, Calls>,
}

impl Effects {
    pub(super) fn destination(&mut self, tx: TxState) -> Option<(TxState, &mut Calls)> {
        if tx.is_active() {
            Some((tx, &mut self.direct))
        } else {
            Some((
                TxState::Definite,
                self.functions.entry(self.current?).or_default(),
            ))
        }
    }

    pub(super) fn finish(self) -> Vec<Violation> {
        let mut findings = self.direct.findings;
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
