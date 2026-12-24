//! Whether a local only holds bind values: every part of what it holds is a
//! literal or comes from a plain parameter. An env value, a query result and
//! anything this cannot follow are not.
use super::super::bindings::Bindings;
use crate::no_unbounded_sql_identifier::rewritten::rewritten;
use no_mistakes_ts_facts::extract::{TextOrigin, ValueExpression, ValueFlowFacts};
use no_mistakes_ts_facts::fx::FxHashSet;
use std::path::Path;

pub(super) fn bind_value(
    bindings: &Bindings<'_>,
    file: &Path,
    scope: usize,
    name: &str,
    at: u32,
) -> bool {
    bindings.facts.get_ts_facts(file).is_some_and(|ts| {
        Walk {
            bindings,
            file,
            flow: ts.value_flow,
            seen: FxHashSet::default(),
        }
        .name(scope, name, at)
    })
}

/// Whether the whole of `value` is a bind value. A call, such as a raw SQL
/// helper around a parameter, is not.
pub(super) fn bind_expression(
    bindings: &Bindings<'_>,
    file: &Path,
    value: &ValueExpression,
) -> bool {
    bindings.facts.get_ts_facts(file).is_some_and(|ts| {
        Walk {
            bindings,
            file,
            flow: ts.value_flow,
            seen: FxHashSet::default(),
        }
        .value(value, None)
    })
}

struct Walk<'a, 'b> {
    bindings: &'a Bindings<'b>,
    file: &'a Path,
    flow: &'a ValueFlowFacts,
    seen: FxHashSet<(usize, String, u32)>,
}

impl Walk<'_, '_> {
    fn name(&mut self, scope: usize, name: &str, at: u32) -> bool {
        let flow = self.flow;
        // A sibling block can declare the same name again. Its own binding wins.
        let binding = self.bindings.value(self.file, scope, name, at);
        if let Some(local) = rewritten(flow, scope, name).filter(|local| {
            local.declared_at <= at
                && binding.is_none_or(|binding| binding.declared_at == local.declared_at)
        }) {
            let key = (scope, name.to_string(), local.declared_at);
            // A value built from itself adds no source of its own.
            if !self.seen.insert(key.clone()) {
                return true;
            }
            let bound = local
                .values
                .iter()
                .all(|(value, origin)| self.value(value, *origin));
            self.seen.remove(&key);
            return bound;
        }
        let Some(binding) = binding else {
            return self.parameter(scope, name, at);
        };
        let key = (binding.scope, binding.name.clone(), binding.declared_at);
        if !self.bindings.keeps_value(self.file, binding) || !self.seen.insert(key.clone()) {
            return false;
        }
        let origin = flow
            .identifier_text_origins
            .as_ref()
            .and_then(|origins| origins.binding(binding.scope, &binding.name, binding.declared_at));
        let bound = self.value(&binding.value, origin);
        self.seen.remove(&key);
        bound
    }

    fn parameter(&self, scope: usize, name: &str, at: u32) -> bool {
        self.bindings.plain_parameter(self.file, scope, name)
            && self.flow.parameters.iter().any(|parameter| {
                parameter.scope == scope
                    && parameter.name == name
                    && parameter.invalidated_at.is_none_or(|write| write > at)
            })
    }

    fn value(&mut self, value: &ValueExpression, origin: Option<&TextOrigin>) -> bool {
        if origin.is_some_and(|origin| origin.literal) {
            return true;
        }
        match value {
            ValueExpression::Named {
                name,
                scope,
                offset,
                ..
            } => self.name(scope.unwrap_or(0), name, *offset),
            // A member chain is judged by its root.
            ValueExpression::Member(base, _) => self.value(base, None),
            ValueExpression::Nullish(left, right)
            | ValueExpression::Either(left, right)
            | ValueExpression::ShortCircuit(_, left, right)
            | ValueExpression::Default(left, right) => {
                self.parts([left.as_ref(), right.as_ref()].into_iter(), origin)
            }
            ValueExpression::Derived(parts) => {
                !parts.is_empty() && self.parts(parts.iter(), origin)
            }
            ValueExpression::Undefined | ValueExpression::Null | ValueExpression::Scalar(_) => true,
            _ => false,
        }
    }

    fn parts<'v>(
        &mut self,
        mut parts: impl Iterator<Item = &'v ValueExpression>,
        origin: Option<&TextOrigin>,
    ) -> bool {
        let mut index = 0;
        parts.all(|part| {
            let origin = origin
                .and_then(|origin| origin.parts.get(index))
                .and_then(Option::as_ref);
            index += 1;
            self.value(part, origin)
        })
    }
}
