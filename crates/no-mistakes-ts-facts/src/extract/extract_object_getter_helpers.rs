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
    if could_invoke_inline_accessor(object, property().as_deref(), kind) {
        collector.value_flow.inline_accessor_calls.push(UnknownCall {
            caller: collector.current_function(),
            caller_id: collector.current_function_id(),
            line: import_line_at(&collector.line_starts, offset as usize),
            offset,
            invocation,
        });
    }
}

fn could_invoke_inline_accessor(
    object: &ObjectExpression<'_>,
    name: Option<&str>,
    kind: ObjectMethodKind,
) -> bool {
    let mut overwritten = fx_set();
    object.properties.iter().rev().find_map(|property| {
        let (key, accessor) = match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                let key = inline_getter_key(&property.key);
                // The literal prototype setter never creates an own property.
                if !property.shorthand
                    && !property.key.is_computed()
                    && key.as_deref() == Some("__proto__")
                {
                    return None;
                }
                (key, false)
            }
            // The opposite accessor preserves the one already declared for a key.
            ObjectPropertyKind::MethodProperty(method)
                if method.kind == ObjectMethodKind::Method || method.kind == kind =>
            {
                (inline_getter_key(&method.key), method.kind == kind)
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
    }).unwrap_or(false)
}

fn inline_getter_key<'a>(key: &oxc_ast::ast::PropertyKey<'a>) -> Option<std::borrow::Cow<'a, str>> {
    use oxc_ast::ast::PropertyKey;
    use oxc_syntax::number::ToJsString;
    match key {
        PropertyKey::NumericLiteral(key) | PropertyKey::StaticNumericLiteral(key) => {
            Some(key.value.to_js_string().into())
        }
        key => crate::ast::property_key_name(key),
    }
}

fn record_object_getter_read(
    collector: &mut ImportCollector,
    member: &StaticMemberExpression<'_>,
    callee: &str,
) {
    let Some((binding, property)) = callee.split_once('.') else {
        return;
    };
    let Some(binding_scope) = collector.callee_binding_scope(callee) else {
        return;
    };
    if collector.has_reassigned_callable_at(binding_scope, callee)
        || collector.has_reassigned_callable_at(binding_scope, binding)
    {
        return;
    }
    let Some(object_id) = collector.callable_binding_at(binding_scope, binding) else {
        return;
    };
    if !collector.has_object_getter_member(object_id, property) {
        return;
    }
    collector.function_calls.push(FunctionCall {
        caller: collector.current_function(),
        caller_id: collector.current_function_id(),
        syntactic_caller: collector.current_syntactic_caller(),
        callee: callee.to_string(),
        line: import_line_at(&collector.line_starts, member.span.start as usize),
        offset: member.span.start,
        is_callback: false,
        invocation: InvocationKind::Call,
        target_identity: CallTargetIdentity::RepositoryFunction,
        callee_binding_scope: Some(binding_scope),
        static_arg: None,
        static_cwd: None,
    });
}

fn is_object_getter(collector: &ImportCollector, callee: &str) -> bool {
    let Some((binding, property)) = callee.split_once('.') else {
        return false;
    };
    let Some(binding_scope) = collector.callee_binding_scope(callee) else {
        return false;
    };
    if collector.has_reassigned_callable_at(binding_scope, binding)
        || collector.has_reassigned_callable_at(binding_scope, callee)
    {
        return false;
    }
    let Some(object_id) = collector.callable_binding_at(binding_scope, binding) else {
        return false;
    };
    collector.has_object_getter_member(object_id, property)
}

fn record_object_setter_assignment(
    collector: &mut ImportCollector,
    callee: &str,
    offset: u32,
) -> bool {
    let Some((binding, property)) = callee.split_once('.') else {
        return false;
    };
    let Some(binding_scope) = collector.callee_binding_scope(callee) else {
        return false;
    };
    if collector.has_reassigned_callable_at(binding_scope, binding)
        || collector.has_reassigned_callable_at(binding_scope, callee)
    {
        return false;
    }
    let Some(object_id) = collector.callable_binding_at(binding_scope, binding) else {
        return false;
    };
    if !collector.has_object_setter_member(object_id, property) {
        return false;
    }
    collector.function_calls.push(FunctionCall {
        caller: collector.current_function(),
        caller_id: collector.current_function_id(),
        syntactic_caller: collector.current_syntactic_caller(),
        callee: callee.to_string(),
        line: import_line_at(&collector.line_starts, offset as usize),
        offset,
        is_callback: false,
        invocation: InvocationKind::Set,
        target_identity: CallTargetIdentity::RepositoryFunction,
        callee_binding_scope: Some(binding_scope),
        static_arg: None,
        static_cwd: None,
    });
    true
}
