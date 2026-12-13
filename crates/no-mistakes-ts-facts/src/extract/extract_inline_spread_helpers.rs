fn push_inline_accessor_call(
    collector: &mut ImportCollector,
    offset: u32,
    invocation: InvocationKind,
) {
    collector.value_flow.inline_accessor_calls.push(UnknownCall {
        caller: collector.current_function(),
        caller_id: collector.current_function_id(),
        line: import_line_at(&collector.line_starts, offset as usize),
        offset,
        invocation,
    });
}

fn is_proto_setter(property: &oxc_ast::ast::ObjectProperty<'_>, key: Option<&str>) -> bool {
    !property.shorthand && !property.key.is_computed() && key == Some("__proto__")
}

fn record_object_spread_getters(collector: &mut ImportCollector, object: &ObjectExpression<'_>) {
    if !collector.collect_call_eligibility {
        return;
    }
    for property in &object.properties {
        let ObjectPropertyKind::SpreadProperty(spread) = property else {
            continue;
        };
        let Expression::ObjectExpression(source) = spread.argument.get_inner_expression() else {
            continue;
        };
        if object_has_effective_getter(source) {
            push_inline_accessor_call(collector, spread.span.start, InvocationKind::Get);
        }
    }
}

fn object_has_effective_getter(object: &ObjectExpression<'_>) -> bool {
    let mut overwritten = fx_set();
    for property in object.properties.iter().rev() {
        match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                let key = inline_accessor_key(&property.key);
                if !is_proto_setter(property, key.as_deref()) {
                    overwritten.extend(key);
                }
            }
            ObjectPropertyKind::MethodProperty(method) if method.kind == ObjectMethodKind::Get => {
                let key = inline_accessor_key(&method.key);
                if key.as_ref().is_none_or(|key| !overwritten.contains(key)) {
                    return true;
                }
            }
            ObjectPropertyKind::MethodProperty(method)
                if method.kind == ObjectMethodKind::Method =>
            {
                overwritten.extend(inline_accessor_key(&method.key));
            }
            ObjectPropertyKind::MethodProperty(_) => {}
            ObjectPropertyKind::SpreadProperty(spread) => {
                collect_static_spread_keys(&spread.argument, &mut overwritten);
            }
        }
    }
    false
}

fn collect_static_spread_keys<'a>(
    argument: &Expression<'a>,
    keys: &mut FxHashSet<std::borrow::Cow<'a, str>>,
) {
    let Expression::ObjectExpression(object) = argument.get_inner_expression() else {
        return;
    };
    for property in &object.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                let key = inline_accessor_key(&property.key);
                if !is_proto_setter(property, key.as_deref()) {
                    keys.extend(key);
                }
            }
            ObjectPropertyKind::MethodProperty(method) => {
                keys.extend(inline_accessor_key(&method.key));
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                collect_static_spread_keys(&spread.argument, keys);
            }
        }
    }
}

fn static_spread_has_key(argument: &Expression<'_>, name: &str) -> bool {
    let Expression::ObjectExpression(object) = argument.get_inner_expression() else {
        return false;
    };
    object.properties.iter().any(|property| match property {
        ObjectPropertyKind::ObjectProperty(property) => {
            let key = inline_accessor_key(&property.key);
            !is_proto_setter(property, key.as_deref()) && key.as_deref() == Some(name)
        }
        ObjectPropertyKind::MethodProperty(method) => {
            inline_accessor_key(&method.key).as_deref() == Some(name)
        }
        ObjectPropertyKind::SpreadProperty(spread) => static_spread_has_key(&spread.argument, name),
    })
}
