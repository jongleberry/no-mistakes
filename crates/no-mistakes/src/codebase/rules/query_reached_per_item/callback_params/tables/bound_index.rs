//! Lazy per-file lookup indexes over value-flow vectors for table resolution.
use crate::codebase::dependencies::extract::{
    ValueBinding, ValueCall, ValueExpression, ValueParameter,
};
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::fx::FxHashMap;

#[derive(Clone, Copy, Default)]
pub(super) struct BindingSlot {
    pub immutable: Option<usize>,
    pub has_unchanged: bool,
}

pub(in super::super::super) struct FileTableIndex {
    bindings: FxHashMap<usize, FxHashMap<String, BindingSlot>>,
    calls: FxHashMap<(u32, u32), usize>,
    mutators: FxHashMap<usize, FxHashMap<String, Option<Vec<usize>>>>,
    parameters: FxHashMap<usize, FxHashMap<String, usize>>,
    iterations: FxHashMap<usize, FxHashMap<String, usize>>,
}

impl FileTableIndex {
    pub(super) fn build(ts: &TsFileFacts) -> Self {
        let flow = &ts.value_flow;
        let mut bindings: FxHashMap<usize, FxHashMap<String, BindingSlot>> = FxHashMap::default();
        for (index, bound) in flow.bindings.iter().enumerate() {
            let slot = bindings
                .entry(bound.scope)
                .or_default()
                .entry(bound.name.clone())
                .or_default();
            if slot.immutable.is_none() && bound.immutable {
                slot.immutable = Some(index);
            }
            if bound.invalidated_at.is_none() {
                slot.has_unchanged = true;
            }
        }
        let mut calls = FxHashMap::default();
        let mut mutators: FxHashMap<usize, FxHashMap<String, Option<Vec<usize>>>> =
            FxHashMap::default();
        for (index, call) in flow.calls.iter().enumerate() {
            calls.entry((call.offset, call.end)).or_insert(index);
            let ValueExpression::Member(array, method) = &call.callee else {
                continue;
            };
            let ValueExpression::Named {
                name,
                scope: Some(scope),
                ..
            } = array.as_ref()
            else {
                continue;
            };
            let entry = match method.as_str() {
                "push" | "unshift" if call.spread_at.is_none() => {
                    mutators
                        .entry(*scope)
                        .or_default()
                        .entry(name.clone())
                        .or_insert_with(|| Some(Vec::new()))
                }
                "push" | "unshift" | "splice" | "fill" => {
                    mutators
                        .entry(*scope)
                        .or_default()
                        .insert(name.clone(), None);
                    continue;
                }
                _ => continue,
            };
            if let Some(indices) = entry {
                indices.push(index);
            }
        }
        let mut parameters: FxHashMap<usize, FxHashMap<String, usize>> = FxHashMap::default();
        for (index, param) in flow.parameters.iter().enumerate() {
            parameters
                .entry(param.scope)
                .or_default()
                .entry(param.name.clone())
                .or_insert(index);
        }
        let mut iterations: FxHashMap<usize, FxHashMap<String, usize>> = FxHashMap::default();
        for (index, bound) in flow.iteration_bindings.iter().enumerate() {
            iterations
                .entry(bound.scope)
                .or_default()
                .entry(bound.name.clone())
                .or_insert(index);
        }
        Self {
            bindings,
            calls,
            mutators,
            parameters,
            iterations,
        }
    }

    pub(super) fn binding(&self, scope: usize, name: &str) -> Option<BindingSlot> {
        self.bindings.get(&scope)?.get(name).copied()
    }

    pub(super) fn call<'a>(&self, ts: &'a TsFileFacts, start: u32, end: u32) -> Option<&'a ValueCall> {
        let index = *self.calls.get(&(start, end))?;
        ts.value_flow.calls.get(index).map(AsRef::as_ref)
    }

    pub(super) fn mutators(&self, scope: usize, name: &str) -> Option<Option<&[usize]>> {
        self.mutators
            .get(&scope)?
            .get(name)
            .map(|entry| entry.as_deref())
    }

    pub(super) fn parameter<'a>(
        &self,
        ts: &'a TsFileFacts,
        scope: usize,
        name: &str,
    ) -> Option<&'a ValueParameter> {
        let index = *self.parameters.get(&scope)?.get(name)?;
        ts.value_flow.parameters.get(index)
    }

    pub(super) fn iteration<'a>(
        &self,
        ts: &'a TsFileFacts,
        scope: usize,
        name: &str,
    ) -> Option<&'a ValueBinding> {
        let index = *self.iterations.get(&scope)?.get(name)?;
        ts.value_flow.iteration_bindings.get(index)
    }
}
