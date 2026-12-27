//! Summarize module helpers once. Resolve nested helpers when called so
//! captured bindings reflect the current enclosing frame. Merely passing
//! a reference as a callback does not execute the helper.
use super::{
    bindings::{Binding, Scope},
    calls::FindingKind,
    scope::TxState,
    walk::{Violation, Walker},
};
use no_mistakes_dynamodb_engine::python::scope_flow::{bind_params, ScopeBinding};
use ruff_python_ast::StmtFunctionDef;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

pub(super) struct ClosureCall {
    pub(super) offset: u32,
    pub(super) line: usize,
    pub(super) id: u32,
    pub(super) uncertain: Option<FindingKind>,
    pub(super) scope: Scope,
}

#[derive(Default)]
pub(super) struct Calls {
    pub(super) closures: Vec<ClosureCall>,
    pub(super) findings: Vec<Violation>,
    pub(super) helpers: Vec<(usize, u32, Option<FindingKind>)>,
}

#[derive(Default)]
pub(super) struct Effects {
    pub(super) current: Option<u32>,
    pub(super) nested: BTreeMap<u32, (Option<u32>, Rc<StmtFunctionDef>)>,
    frames: BTreeMap<Option<u32>, Scope>,
    pub(super) nonlocals: BTreeMap<u32, BTreeSet<String>>,
    active: BTreeSet<u32>,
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

impl Walker<'_, '_> {
    // A closure sees bindings at invocation, including assignments that
    // happened after its definition. Keep these effects local to this call.
    pub(super) fn follow_nested(
        &mut self,
        tx: TxState,
        calls: Vec<ClosureCall>,
        caller: &mut Scope,
        direct: Option<u32>,
    ) {
        let mut pending = calls.into_iter();
        while let Some(ClosureCall {
            offset,
            line,
            id,
            uncertain,
            scope,
        }) = pending.next()
        {
            let Some((owner, node)) = self.effects.nested.get(&id).cloned() else {
                continue;
            };
            if !self.effects.active.insert(id) {
                continue;
            }
            // A sibling called from another helper captures their common
            // parent, even if the caller has a parameter of the same name.
            self.effects
                .frames
                .insert(self.effects.current, scope.clone());
            let mut inner = self.effects.frames.get(&owner).unwrap_or(&scope).clone();
            if let Some(names) = self
                .effects
                .current
                .and_then(|id| self.effects.nonlocals.get(&id))
            {
                // The caller might have updated a shared nonlocal before
                // invoking this sibling, even before returning to the owner.
                for name in names {
                    inner.insert(
                        name.clone(),
                        scope.get(name).cloned().unwrap_or(Binding::Local),
                    );
                }
            }
            bind_params(&node.parameters, &mut inner, Binding::Local);
            let outer = self.effects.current.replace(id);
            let (prev_loop, prev_try) =
                (self.loop_exits.take(), std::mem::take(&mut self.try_states));
            self.stmts(&node.body, &mut inner, TxState::None);
            (self.loop_exits, self.try_states) = (prev_loop, prev_try);
            self.effects.current = outer;
            self.effects.write_nonlocals(
                id,
                owner,
                &inner,
                uncertain.is_some() || direct != Some(offset),
            );
            self.effects
                .restore_frame(outer, &scope, caller, pending.as_mut_slice());
            self.effects.active.remove(&id);
            let Some(body) = self.effects.functions.remove(&id) else {
                continue;
            };
            if let Some((_, out)) = self.effects.destination(tx) {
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
}

impl Effects {
    fn write_nonlocals(&mut self, id: u32, owner: Option<u32>, inner: &Scope, conditional: bool) {
        let Some(names) = self.nonlocals.remove(&id) else {
            return;
        };
        let Some(frame) = self.frames.get_mut(&owner) else {
            return;
        };
        for name in names {
            let value = inner.get(&name).cloned().unwrap_or(Binding::Local);
            let old = frame.get(&name).cloned().unwrap_or(Binding::Local);
            let next = if old != value && conditional {
                old.combine_uncertain(value)
            } else {
                value
            };
            frame.insert(name, next);
        }
    }

    fn restore_frame(
        &mut self,
        outer: Option<u32>,
        before: &Scope,
        caller: &mut Scope,
        pending: &mut [ClosureCall],
    ) {
        let Some(frame) = self.frames.remove(&outer) else {
            return;
        };
        for (name, binding) in frame {
            if before.get(&name) == Some(&binding) {
                continue;
            }
            for call in pending.iter_mut() {
                call.scope.insert(name.clone(), binding.clone());
            }
            caller.insert(name, binding);
        }
    }
}
