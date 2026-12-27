use super::{CallableId, FxHashMap, ResultKind, ValueExpression};
use no_mistakes_ts_facts::extract::{unique_closed_collection, RegistryKind, ValueFlowFacts};
use no_mistakes_ts_facts::fx::FxHashSet;

/// Index declaration facts once per producer, after all mutations are known.
pub(super) struct Values<'a> {
    flow: &'a ValueFlowFacts,
    parameters: FxHashMap<(CallableId, usize, &'a str), usize>,
    literals: FxHashSet<(usize, &'a str)>,
    records: FxHashSet<(usize, &'a str)>,
}

impl<'a> Values<'a> {
    pub(super) fn new(flow: &'a ValueFlowFacts) -> Self {
        let mut parameters = FxHashMap::default();
        for param in &flow.parameters {
            if param.projection.is_empty()
                && !param.has_default
                && param.invalidated_at.is_none()
                && param.mutation_contexts.is_empty()
            {
                parameters.insert((param.owner, param.scope, param.name.as_str()), param.index);
            }
        }
        let mut literals = FxHashSet::default();
        if let Some(origins) = &flow.identifier_text_origins {
            for binding in &flow.bindings {
                if binding.immutable
                    && origins
                        .binding(binding.scope, &binding.name, binding.declared_at)
                        .is_some_and(|origin| origin.literal)
                {
                    literals.insert((binding.scope, binding.name.as_str()));
                }
            }
        }
        let mut records = FxHashSet::default();
        for (scope, name) in flow.identifiers.record_returns.values() {
            if unique_closed_collection(flow, name, RegistryKind::Object)
                && flow
                    .closed_string_registries
                    .iter()
                    .any(|r| r.scope == *scope && r.name == *name)
            {
                records.insert((*scope, name.as_str()));
            }
        }
        Self {
            flow,
            parameters,
            literals,
            records,
        }
    }

    pub(super) fn return_kind(
        &self,
        id: CallableId,
        position: usize,
        value: &ValueExpression,
    ) -> ResultKind {
        let finite = if self.flow.async_callables.contains(&id) {
            ResultKind::AwaitedFinite
        } else {
            ResultKind::Finite
        };
        if let Some((scope, name)) = self.flow.identifiers.record_returns.get(&position) {
            return if self.records.contains(&(*scope, name.as_str())) {
                finite
            } else {
                ResultKind::Opaque
            };
        }
        match value {
            ValueExpression::Unknown | ValueExpression::Undefined | ValueExpression::Null => finite,
            ValueExpression::Named {
                name,
                scope: Some(scope),
                ..
            } => {
                if self.literals.contains(&(*scope, name.as_str())) {
                    return finite;
                }
                if finite == ResultKind::AwaitedFinite {
                    return ResultKind::Opaque;
                }
                self.parameters
                    .get(&(id, *scope, name.as_str()))
                    .copied()
                    .map(ResultKind::Argument)
                    .unwrap_or_default()
            }
            _ => ResultKind::Opaque,
        }
    }
}
