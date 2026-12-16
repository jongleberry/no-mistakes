use super::control_flow::name;
use super::literals::{prop_key_name, unwrap_ast};
use crate::flow_index::{subset_mask, Binding, FlowIndex, Request};
use oxc_ast::ast::{Expression, ObjectPropertyKind, ReturnStatement};
use rustc_hash::FxHashSet;

pub(super) enum LeftoversSource {
    Alias(Request),
    Field(Request, u8),
}

impl FlowIndex {
    pub(super) fn leftovers_guard(&self, test: &Expression<'_>) -> Option<(LeftoversSource, bool)> {
        use oxc_syntax::operator::BinaryOperator::{StrictEquality, StrictInequality};
        let test = unwrap_ast(test);
        let (value, on_true) = match test {
            Expression::Identifier(_) | Expression::StaticMemberExpression(_) => (test, false),
            Expression::UnaryExpression(expr) if expr.operator.is_not() => (&expr.argument, true),
            Expression::BinaryExpression(expr)
                if matches!(expr.operator, StrictEquality | StrictInequality) =>
            {
                let other = if self.absence_literal(&expr.right) {
                    &expr.left
                } else if self.absence_literal(&expr.left) {
                    &expr.right
                } else {
                    return None;
                };
                (other, expr.operator == StrictEquality)
            }
            _ => return None,
        };
        let source = match unwrap_ast(value) {
            Expression::Identifier(id) => LeftoversSource::Alias(self.request(id.name.as_str())),
            Expression::StaticMemberExpression(member) => {
                let mask = subset_mask(member.property.name.as_str());
                if mask == 0 {
                    return None;
                }
                LeftoversSource::Field(self.request(&name(&member.object)?), mask)
            }
            _ => return None,
        };
        Some((source, on_true))
    }

    pub(super) fn absence_literal(&self, expr: &Expression<'_>) -> bool {
        match unwrap_ast(expr) {
            Expression::NullLiteral(_) => true,
            Expression::Identifier(id) => self.timers.global_undefined(id),
            _ => false,
        }
    }

    pub(super) fn apply_leftovers_guard(
        &mut self,
        guard: Option<&(LeftoversSource, bool)>,
        branch: bool,
    ) {
        if let Some((source, on_true)) = guard {
            if let Some(paths) = self.batch_paths().filter(|_| *on_true == branch) {
                match source {
                    LeftoversSource::Alias(source) => paths.no_leftovers(source),
                    LeftoversSource::Field(source, field) => {
                        paths.no_leftovers_field(source, *field)
                    }
                }
            }
        }
    }

    pub(super) fn record_discarded_leftovers(&mut self) {
        let calls: FxHashSet<_> = self
            .batch_paths()
            .into_iter()
            .flat_map(|paths| paths.stripped_calls())
            .collect();
        for call in calls {
            self.calls.entry(call).or_default().batch_lost = true;
        }
    }

    pub(super) fn record_batch_return(&mut self, stmt: &ReturnStatement<'_>) {
        let mut stripped: FxHashSet<_> = self
            .batch_paths()
            .into_iter()
            .flat_map(|paths| paths.stripped_calls())
            .collect();
        if stmt.argument.is_none() {
            let calls: Vec<_> = self
                .batch_paths()
                .into_iter()
                .flat_map(|paths| paths.observed_leftovers())
                .collect();
            for (call, fields) in calls {
                self.calls.entry(call).or_default().bare_return_loss |= fields;
            }
        }
        if let Some(id) = stmt.argument.as_ref().and_then(name) {
            self.forward_subset(&id, &mut stripped);
        }
        if let Some(Expression::ObjectExpression(object)) = &stmt.argument {
            let mut keys = FxHashSet::default();
            let mut plain_object = true;
            let names: Vec<_> = object
                .properties
                .iter()
                .filter_map(|property| {
                    let ObjectPropertyKind::ObjectProperty(property) = property else {
                        plain_object = false;
                        return None;
                    };
                    plain_object &=
                        prop_key_name(&property.key).is_some_and(|key| keys.insert(key));
                    name(&property.value)
                })
                .collect();
            if plain_object {
                for id in &names {
                    self.forward_subset(id, &mut stripped);
                }
            }
        }
        for call in stripped {
            self.calls.entry(call).or_default().batch_lost = true;
        }
    }

    fn proves_return_binding(&self, id: &str, binding: Binding) -> bool {
        self.current.is_some_and(|key| {
            self.loops[&key]
                .batch_paths
                .proves_binding(&self.request(id), binding)
        })
    }

    fn forward_subset(&mut self, id: &str, stripped: &mut FxHashSet<usize>) {
        let Some(Binding::Subset(call)) = self.binding(id) else {
            return;
        };
        if self
            .calls
            .get(&call)
            .is_some_and(|response| response.chunk_request)
            && self.proves_return_binding(id, Binding::Subset(call))
            && stripped.remove(&call)
        {
            self.calls.entry(call).or_default().batch_forwarded = true;
        }
    }

    pub(super) fn strip_batch_response(&mut self, call: usize) {
        if let Some(paths) = self.batch_paths() {
            paths.strip(call);
            self.calls.entry(call).or_default().batch_stripped = true;
        }
    }
}
