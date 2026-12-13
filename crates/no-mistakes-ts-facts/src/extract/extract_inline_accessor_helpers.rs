fn record_inline_computed_accessor(
    collector: &mut ImportCollector,
    member: &ComputedMemberExpression<'_>,
    invocation: InvocationKind,
) {
    use crate::{ast, syntax_helpers::unwrap_ts_wrappers};
    use oxc_syntax::number::ToJsString;
    record_inline_accessor(collector, &member.object, member.span.start, invocation, || {
        match unwrap_ts_wrappers(&member.expression) {
            Expression::StringLiteral(key) => Some(ast::js_literal(key)),
            Expression::NumericLiteral(key) => Some(key.value.to_js_string().into()),
            Expression::UnaryExpression(key) => negative_numeric_key(key),
            Expression::TemplateLiteral(key) if key.expressions.is_empty() => {
                let quasi = key.quasis.first()?;
                quasi.value.cooked?;
                Some(ast::template_quasi_text(quasi))
            }
            _ => None,
        }
    });
}

fn record_inline_accessor<'key>(
    collector: &mut ImportCollector,
    receiver: &Expression<'_>,
    offset: u32,
    invocation: InvocationKind,
    property: impl FnOnce() -> Option<std::borrow::Cow<'key, str>>,
) {
    if !collector.collect_call_eligibility {
        return;
    }
    let Expression::ObjectExpression(object) = crate::syntax_helpers::unwrap_ts_wrappers(receiver) else {
        return;
    };
    let kind = if invocation == InvocationKind::Get {
        ObjectMethodKind::Get
    } else {
        ObjectMethodKind::Set
    };
    // Inline accessor bodies have no modeled receiver. Record uncertainty
    // where the accessor can execute.
    if could_invoke_inline_accessor(object, property().as_deref(), kind, &mut fx_set()) {
        collector.value_flow.inline_accessor_calls.push(UnknownCall {
            caller: collector.current_function(),
            caller_id: collector.current_function_id(),
            line: import_line_at(&collector.line_starts, offset as usize),
            offset,
            invocation,
        });
    }
}

fn could_invoke_inline_accessor<'a>(
    object: &ObjectExpression<'a>,
    name: Option<&str>,
    kind: ObjectMethodKind,
    overwritten: &mut FxHashSet<std::borrow::Cow<'a, str>>,
) -> bool {
    let mut prototype = None;
    let mut own_getter = false;
    let mut getter_keys = Vec::new();
    let own_property = object.properties.iter().rev().find_map(|property| {
        let (key, accessor) = match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                let key = inline_accessor_key(&property.key);
                // The literal prototype setter never creates an own property.
                if is_proto_setter(property, key.as_deref()) {
                    if kind == ObjectMethodKind::Set {
                        prototype = Some(&property.value);
                    }
                    return None;
                }
                (key, false)
            }
            // The opposite accessor preserves the one already declared for a key.
            ObjectPropertyKind::MethodProperty(method)
                if method.kind == ObjectMethodKind::Method || method.kind == kind =>
            {
                (inline_accessor_key(&method.key), method.kind == kind)
            }
            ObjectPropertyKind::MethodProperty(method) if kind == ObjectMethodKind::Set => {
                let key = inline_accessor_key(&method.key);
                if let Some(name) = name {
                    own_getter |= key.as_deref() == Some(name);
                } else {
                    getter_keys.extend(key);
                }
                return None;
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                return static_spread_outcome(&spread.argument, name);
            }
            _ => return None,
        };
        if let Some(read) = name {
            return match key.as_deref() {
                Some(key) if read == key => Some(accessor),
                None if accessor => Some(true),
                _ => None,
            };
        }
        if accessor {
            return key.as_ref().is_none_or(|key| !overwritten.contains(key)).then_some(true);
        }
        overwritten.extend(key);
        None
    });
    // An own data property or getter blocks the inherited setter. An own
    // getter may also be paired with a setter declared earlier in the literal.
    own_property.unwrap_or_else(|| {
        overwritten.extend(getter_keys);
        !own_getter
            && prototype.is_some_and(|value| prototype_may_supply_setter(value, name, overwritten))
    })
}

fn prototype_may_supply_setter<'a>(
    value: &Expression<'a>,
    name: Option<&str>,
    overwritten: &mut FxHashSet<std::borrow::Cow<'a, str>>,
) -> bool {
    match value.get_inner_expression() {
        Expression::ObjectExpression(object) => {
            could_invoke_inline_accessor(object, name, ObjectMethodKind::Set, overwritten)
        }
        Expression::RegExpLiteral(_) => true,
        value => !value.is_literal() && !value.is_string_literal(),
    }
}

fn is_proto_setter(property: &oxc_ast::ast::ObjectProperty<'_>, key: Option<&str>) -> bool {
    !property.shorthand && !property.key.is_computed() && key == Some("__proto__")
}

/// Returns `Some(true)` if the spread source contains an accessor (uncertain),
/// `Some(false)` if it defines `name` as an own data/method property, or `None`.
fn static_spread_outcome(argument: &Expression<'_>, name: Option<&str>) -> Option<bool> {
    let Expression::ObjectExpression(object) = argument.get_inner_expression() else {
        return None;
    };
    let mut overwrites = false;
    for property in &object.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                let key = inline_accessor_key(&property.key);
                if !is_proto_setter(property, key.as_deref())
                    && name.is_some()
                    && key.as_deref() == name
                {
                    overwrites = true;
                }
            }
            ObjectPropertyKind::MethodProperty(method) if method.kind != ObjectMethodKind::Method => {
                return Some(true);
            }
            ObjectPropertyKind::MethodProperty(method) => {
                if name.is_some() && inline_accessor_key(&method.key).as_deref() == name {
                    overwrites = true;
                }
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                match static_spread_outcome(&spread.argument, name) {
                    Some(true) => return Some(true),
                    Some(false) => overwrites = true,
                    None => {}
                }
            }
        }
    }
    overwrites.then_some(false)
}

fn negative_numeric_key<'a>(
    unary: &oxc_ast::ast::UnaryExpression<'_>,
) -> Option<std::borrow::Cow<'a, str>> {
    use oxc_syntax::number::ToJsString;
    if unary.operator != oxc_ast::ast::UnaryOperator::UnaryNegation {
        return None;
    }
    let Expression::NumericLiteral(key) = unary.argument.get_inner_expression() else {
        return None;
    };
    Some((-key.value).to_js_string().into())
}

fn inline_accessor_key<'a>(key: &oxc_ast::ast::PropertyKey<'a>) -> Option<std::borrow::Cow<'a, str>> {
    use oxc_ast::ast::PropertyKey;
    use oxc_syntax::number::ToJsString;
    match key {
        PropertyKey::NumericLiteral(key) | PropertyKey::StaticNumericLiteral(key) => {
            Some(key.value.to_js_string().into())
        }
        PropertyKey::UnaryExpression(key) => negative_numeric_key(key),
        key => crate::ast::property_key_name(key),
    }
}
