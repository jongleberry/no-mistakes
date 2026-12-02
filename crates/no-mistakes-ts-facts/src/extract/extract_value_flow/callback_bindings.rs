use super::*;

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
                    let LiteralProperty::Found(value_expr) =
                        object_literal_property(object_init, &key)
                    else {
                        continue;
                    };
                    let prop_ordinary = self.value_expression(value_expr);
                    self.note_callback_pattern(
                        &property.value,
                        value_expr,
                        &prop_ordinary,
                        mutable,
                        true,
                    );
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
}

enum LiteralProperty<'a> {
    Absent,
    Found(&'a Expression<'a>),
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
                let key = (property.kind == PropertyKind::Init)
                    .then(|| write_targets::property_key(&property.key))
                    .flatten();
                if key.as_deref() == Some(target) {
                    state = LiteralProperty::Found(&property.value);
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
