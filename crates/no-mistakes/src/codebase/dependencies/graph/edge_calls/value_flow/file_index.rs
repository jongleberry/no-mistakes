use std::sync::Arc;
use super::{ValueCall, FlowFileIndex, CallableId, FxHashMap, fx_map, fx_set, InvocationKind, inline_inputs, prepared_receivers, index_scoped_names};

impl FlowFileIndex {
    pub(in super::super) fn new(
        flow: &crate::codebase::dependencies::extract::ValueFlowFacts,
        scopes: &[(CallableId, String)],
        function_calls: &[crate::codebase::dependencies::extract::FunctionCall],
    ) -> Self {
        let mut returns: FxHashMap<_, Vec<_>> = fx_map();
        for (owner, value) in &flow.returns {
            returns.entry(*owner).or_default().push(value.clone());
        }
        let mut index = Self {
            builtin_callbacks: Vec::new(),
            forwarded_callbacks: fx_set(),
            native_callbacks: fx_set(),
            callable_value_uses: flow.callable_value_uses.clone(),
            synthetic_callbacks: function_calls
                .iter()
                .filter(|call| {
                    call.invocation == InvocationKind::Callback
                        && call.callee_binding_scope.is_none()
                })
                .map(|call| call.callee.clone())
                .collect(),
            immediate_factory_results: flow
                .calls
                .iter()
                .filter_map(|call| inline_inputs::immediate_call(&call.callee))
                .collect(),
            receiver_mutations: flow.receiver_mutations.as_ref().map(|histories| {
                std::sync::Arc::new(prepared_receivers::PreparedReceiverMutations::new(
                    std::sync::Arc::clone(histories),
                ))
            }),
            possible_receiver_mutations: flow.possible_receiver_mutations.as_ref().map(
                |histories| {
                    std::sync::Arc::new(prepared_receivers::PreparedReceiverMutations::new(
                        std::sync::Arc::clone(histories),
                    ))
                },
            ),
            async_callables: flow.async_callables.clone(),
            generator_callables: flow.generator_callables.clone(),
            sites: fx_map(),
            scopes: scopes.iter().cloned().collect(),
            bindings: index_scoped_names(
                flow.bindings
                    .iter()
                    .map(|value| ((value.scope, value.name.clone()), value.clone())),
            ),
            for_of_escapes: flow.for_of.escaped.clone(),
            for_of_calls: flow.for_of.calls.iter().cloned().collect(),
            parameters: index_scoped_names(
                flow.parameters
                    .iter()
                    .map(|value| ((value.scope, value.name.clone()), value.clone())),
            ),
            returns,
            calls: fx_map(),
        };
        index.calls.reserve(flow.calls.len());
        index.sites.reserve(flow.calls.len());
        for call in &flow.calls {
            index.index_call(Arc::clone(call));
        }
        index
    }

    pub(super) fn index_call(&mut self, call: Arc<ValueCall>) {
        self.sites
            .entry(call.offset)
            .and_modify(|keys| keys.insert(&call))
            .or_insert_with(|| SiteKeys::single(&call));
        self.calls.insert((call.offset, call.end), call);
    }
}

// Most offsets have one callee. Keep its spelling on the shared call and
// allocate a name index only when distinct callees start at the same byte.
#[derive(Clone)]
pub(super) enum SiteKeys {
    Single(Arc<ValueCall>, (u32, u32)),
    Multiple(FxHashMap<String, (u32, u32)>),
}

impl SiteKeys {
    fn single(call: &Arc<ValueCall>) -> Self {
        Self::Single(Arc::clone(call), (call.offset, call.end))
    }

    fn insert(&mut self, call: &Arc<ValueCall>) {
        let key = (call.offset, call.end);
        match self {
            Self::Single(first, _) if first.source_callee == call.source_callee => {
                *self = Self::single(call);
            }
            Self::Single(first, prior) => {
                let mut keys = fx_map();
                keys.insert(first.source_callee.clone(), *prior);
                keys.insert(call.source_callee.clone(), key);
                *self = Self::Multiple(keys);
            }
            Self::Multiple(keys) => {
                keys.insert(call.source_callee.clone(), key);
            }
        }
    }

    pub(super) fn get(&self, callee: &str) -> Option<&(u32, u32)> {
        match self {
            Self::Single(call, key) => (call.source_callee == callee).then_some(key),
            Self::Multiple(keys) => keys.get(callee),
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "file_index/tests.rs"]
mod tests;
