use super::{Bindings, Path, ValueExpression, ValueParameter, ValueType};
use no_mistakes_ts_facts::extract::TextOrigin;
use no_mistakes_ts_facts::fx::FxHashSet;

#[derive(Default)]
pub(super) struct Seen {
    parameters: FxHashSet<usize>,
    bindings: FxHashSet<(usize, String, u32)>,
}

impl Bindings<'_> {
    pub(super) fn closed_parameter_default(
        &self,
        file: &Path,
        parameter: &ValueParameter,
        seen: &mut Seen,
    ) -> bool {
        if !parameter.has_default {
            return true;
        }
        if !seen.parameters.insert(parameter.initialization_order) {
            return false;
        }
        let origin = self
            .facts
            .get_ts_facts(file)
            .and_then(|ts| ts.value_flow.identifier_text_origins.as_deref())
            .and_then(|origins| origins.parameter_default(parameter.initialization_order));
        let closed = self.closed_default_expr(file, &parameter.default, origin, seen);
        seen.parameters.remove(&parameter.initialization_order);
        closed
    }

    fn closed_default_expr(
        &self,
        file: &Path,
        value: &ValueExpression,
        origin: Option<&TextOrigin>,
        seen: &mut Seen,
    ) -> bool {
        if origin.is_some_and(|origin| origin.literal) {
            return true;
        }
        match value {
            ValueExpression::Null | ValueExpression::Undefined => true,
            ValueExpression::Named {
                name,
                scope: Some(scope),
                offset,
                ..
            } => self.closed_default_name(file, *scope, name, *offset, seen),
            ValueExpression::Nullish(left, right) => {
                self.closed_default_parts(file, [left.as_ref(), right.as_ref()], origin, seen)
            }
            ValueExpression::Derived(parts) => {
                !parts.is_empty() && self.closed_default_parts(file, parts.iter(), origin, seen)
            }
            ValueExpression::Member(base, _) => self.closed_enum_member(file, base),
            _ => false,
        }
    }

    fn closed_enum_member(&self, file: &Path, base: &ValueExpression) -> bool {
        let ValueExpression::Named { name, scope, .. } = base else {
            return false;
        };
        if scope.is_some_and(|scope| scope != 0) {
            return false;
        }
        if self.is_string_enum(file, name) {
            return true;
        }
        let Some(graph) = self.graph else {
            return false;
        };
        graph
            .imported_type(file, name)
            .is_some_and(|(producer, local)| self.is_string_enum(&producer, &local))
            || crate::sql_cross_file::unique_export(graph, self.facts, &self.routes, file, name)
                .is_some_and(|unique| self.is_string_enum(&unique.producer, &unique.exported))
    }

    fn is_string_enum(&self, file: &Path, name: &str) -> bool {
        self.facts.get_ts_facts(file).is_some_and(|ts| {
            matches!(
                ts.value_flow.identifiers.interfaces.get(name),
                Some(ValueType::FiniteStringLiterals)
            )
        })
    }

    fn closed_default_parts<'a>(
        &self,
        file: &Path,
        parts: impl IntoIterator<Item = &'a ValueExpression>,
        origin: Option<&TextOrigin>,
        seen: &mut Seen,
    ) -> bool {
        parts.into_iter().enumerate().all(|(index, part)| {
            let part_origin = origin
                .and_then(|origin| origin.parts.get(index))
                .and_then(Option::as_ref);
            self.closed_default_expr(file, part, part_origin, seen)
        })
    }

    fn closed_default_name(
        &self,
        file: &Path,
        scope: usize,
        name: &str,
        at: u32,
        seen: &mut Seen,
    ) -> bool {
        if let Some(binding) = self.value(file, scope, name, at) {
            if !self.keeps_value(file, binding) {
                return false;
            }
            let key = (binding.scope, binding.name.clone(), binding.declared_at);
            if !seen.bindings.insert(key.clone()) {
                return false;
            }
            let origin = self
                .facts
                .get_ts_facts(file)
                .and_then(|ts| ts.value_flow.identifier_text_origins.as_deref())
                .and_then(|origins| {
                    origins.binding(binding.scope, &binding.name, binding.declared_at)
                });
            let closed = self.closed_default_expr(file, &binding.value, origin, seen);
            seen.bindings.remove(&key);
            return closed;
        }
        let parameters = self.scoped_parameters(file, scope, name);
        !parameters.is_empty()
            && parameters
                .iter()
                .all(|parameter| self.closed_type_with_seen(file, parameter, seen))
    }
}
