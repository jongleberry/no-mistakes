use super::{
    callback_escapes, expressions, write_targets, BindingPattern, CallableId, Expression,
    ImportCollector, ObjectExpression, ObjectMethodKind, ObjectPropertyKind, ValueExpression,
    VariableDeclarator,
};

impl ImportCollector {
    pub(in super::super) fn note_callback_binding(
        &mut self,
        declarator: &VariableDeclarator<'_>,
        init: &Expression<'_>,
        ordinary: &ValueExpression,
        mutable: bool,
    ) {
        if self
            .unreachable_value_binding_after
            .is_some_and(|cutoff| declarator.span.start >= cutoff)
        {
            return;
        }
        self.note_callback_pattern(&declarator.id, init, ordinary, mutable, false);
    }

    fn note_callback_pattern(
        &mut self,
        pattern: &BindingPattern<'_>,
        init: &Expression<'_>,
        ordinary: &ValueExpression,
        mutable: bool,
        destructured: bool,
    ) {
        match pattern {
            BindingPattern::ObjectPattern(object_pattern) => {
                let Expression::ObjectExpression(object_init) =
                    expressions::unwrap_value_wrappers(init)
                else {
                    return;
                };
                for property in &object_pattern.properties {
                    let Some(key) = (!property.key.is_computed())
                        .then(|| write_targets::property_key(&property.key))
                        .flatten()
                    else {
                        continue;
                    };
                    match object_literal_property(object_init, &key) {
                        LiteralProperty::Found(value_expr) => {
                            let prop_ordinary = self.value_expression(value_expr);
                            self.note_callback_pattern(
                                &property.value,
                                value_expr,
                                &prop_ordinary,
                                mutable,
                                true,
                            );
                        }
                        LiteralProperty::Absent => {
                            if let BindingPattern::AssignmentPattern(assign) = &property.value {
                                let right_ordinary = self.value_expression(&assign.right);
                                self.note_callback_pattern(
                                    &assign.left,
                                    &assign.right,
                                    &right_ordinary,
                                    mutable,
                                    true,
                                );
                            }
                        }
                        LiteralProperty::Callable(callable) => {
                            self.note_callable_pattern(&property.value, callable);
                        }
                        LiteralProperty::Unresolved => {}
                    }
                }
            }
            BindingPattern::AssignmentPattern(assign) => {
                if let BindingPattern::BindingIdentifier(binding) = &assign.left {
                    let Some(scope) = self.callee_binding_scope(binding.name.as_str()) else {
                        return;
                    };
                    let left = self.callback_escape_value(init);
                    let right = self.callback_escape_value(&assign.right);
                    let value = ValueExpression::Default(
                        std::sync::Arc::new(left),
                        std::sync::Arc::new(right),
                    );
                    self.value_flow
                        .callbacks
                        .bindings
                        .entry(scope)
                        .or_default()
                        .insert(binding.name.to_string(), value);
                }
            }
            BindingPattern::BindingIdentifier(binding) => {
                let Some(scope) = self.callee_binding_scope(binding.name.as_str()) else {
                    return;
                };
                let value = self
                    .callback_alternative(init)
                    .or_else(|| self.callback_aggregate_alternative(init, ordinary))
                    .or_else(|| {
                        ((mutable || destructured)
                            && callback_escapes::may_carry_callback(ordinary))
                        .then(|| ordinary.clone())
                    });
                if let Some(value) = value {
                    if !mutable {
                        self.note_invocation_binding(scope, binding.name.as_str(), init);
                    }
                    self.value_flow
                        .callbacks
                        .bindings
                        .entry(scope)
                        .or_default()
                        .insert(binding.name.to_string(), value);
                }
            }
            _ => {}
        }
    }

    fn note_callable_pattern(&mut self, pattern: &BindingPattern<'_>, callable: CallableId) {
        match pattern {
            BindingPattern::BindingIdentifier(binding) => {
                if let Some(scope) = self.callee_binding_scope(binding.name.as_str()) {
                    self.value_flow
                        .callbacks
                        .bindings
                        .entry(scope)
                        .or_default()
                        .insert(
                            binding.name.to_string(),
                            ValueExpression::Callable(callable),
                        );
                }
            }
            BindingPattern::AssignmentPattern(assign) => {
                self.note_callable_pattern(&assign.left, callable);
            }
            _ => {}
        }
    }
}

#[derive(Debug)]
enum LiteralProperty<'a> {
    Absent,
    Found(&'a Expression<'a>),
    Callable(CallableId),
    Unresolved,
}

fn object_literal_property<'a>(
    object: &'a ObjectExpression<'a>,
    target: &str,
) -> LiteralProperty<'a> {
    let mut state = LiteralProperty::Absent;
    for property in &object.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                let key = write_targets::property_key(&property.key);
                if key.as_deref() == Some(target) {
                    state = LiteralProperty::Found(&property.value);
                } else if key.is_none() {
                    state = LiteralProperty::Unresolved;
                }
            }
            ObjectPropertyKind::MethodProperty(property) => {
                let key = write_targets::property_key(&property.key);
                if key.as_deref() == Some(target) {
                    state = if property.kind == ObjectMethodKind::Method {
                        LiteralProperty::Callable(CallableId(property.value.span.start))
                    } else {
                        LiteralProperty::Unresolved
                    };
                } else if key.is_none() {
                    state = LiteralProperty::Unresolved;
                }
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                if let Expression::ObjectExpression(inner) =
                    expressions::unwrap_value_wrappers(&spread.argument)
                {
                    match object_literal_property(inner, target) {
                        LiteralProperty::Absent => {}
                        next => state = next,
                    }
                } else {
                    state = LiteralProperty::Unresolved;
                }
            }
        }
    }
    state
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "callback_bindings_tests.rs"]
mod tests;
