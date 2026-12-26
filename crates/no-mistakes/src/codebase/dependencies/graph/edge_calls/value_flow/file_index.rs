use super::{FlowFileIndex, CallableId, FxHashMap, fx_map, fx_set, InvocationKind, inline_inputs, prepared_receivers, index_scoped_names};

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
        let mut sites: FxHashMap<_, SitesAtOffset> = fx_map();
        for call in &flow.calls {
            sites
                .entry(call.offset)
                .or_default()
                .insert(call.source_callee.clone(), (call.offset, call.end));
        }
        Self {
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
            sites,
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
            calls: flow
                .calls
                .iter()
                .map(|call| ((call.offset, call.end), call.clone()))
                .collect(),
        }
    }
}

type SpanKey = (u32, u32);

/// Most offsets have one spelling. A different spelling at the same offset
/// (including a synthetic callback) still needs independent last-write wins.
#[derive(Clone, Default)]
pub(super) enum SitesAtOffset {
    #[default]
    Empty,
    One(String, SpanKey),
    Many(FxHashMap<String, SpanKey>),
}

impl SitesAtOffset {
    pub(super) fn insert(&mut self, name: String, span: SpanKey) {
        match self {
            Self::Empty => *self = Self::One(name, span),
            Self::One(previous, key) if *previous == name => *key = span,
            Self::One(previous, key) => {
                let mut entries = fx_map();
                entries.insert(std::mem::take(previous), *key);
                entries.insert(name, span);
                *self = Self::Many(entries);
            }
            Self::Many(entries) => {
                entries.insert(name, span);
            }
        }
    }

    pub(super) fn get(&self, name: &str) -> Option<&SpanKey> {
        match self {
            Self::Empty => None,
            Self::One(previous, key) => (previous == name).then_some(key),
            Self::Many(entries) => entries.get(name),
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "file_index_tests.rs"]
mod tests;
