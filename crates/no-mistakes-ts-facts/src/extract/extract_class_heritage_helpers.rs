/// Synthetic ancestry marker; never a source call target.
pub const DYNAMIC_BASE_CALLEE: &str = "<unknown>";

/// Preserve declared ancestry, including a dynamic base with unknown identity.
/// Constructing a derived class also constructs its statically named base.
/// This synthetic transition is never a source call for call-based checks.
fn record_class_base_construction(
    collector: &mut ImportCollector,
    class_name: &str,
    class_id: CallableId,
    class: &Class<'_>,
) {
    record_class_base_construction_inner(collector, class_name, class_id, class, true);
}

fn record_class_base_construction_inner(
    collector: &mut ImportCollector,
    class_name: &str,
    class_id: CallableId,
    class: &Class<'_>,
    record_namespace: bool,
) {
    let Some(expression) = class.heritage_expression() else {
        return;
    };
    if collector.collect_value_flow {
        let value = collector.value_expression(expression);
        if !matches!(value, ValueExpression::Unknown) {
            collector
                .receiver_dispatch
                .heritage_bases
                .push(ClassHeritageBase {
                    class_id,
                    scope: class_name.to_string(),
                    expression: value,
                });
        }
    }
    // A dynamic base still declares ancestry. Do not infer that a factory
    // preserves an Error argument, or pretend its result is a global root.
    let (base, target_identity) = match simple_callee_name(expression) {
        Some(base) => {
            collector.record_class_local_base(class_id, base.clone());
            let identity = collector.call_target_identity(&base);
            (base, identity)
        }
        // Preserve the existing class-expression boundary; this fallback is
        // for declarations whose dynamic ancestry used to disappear entirely.
        None if class.r#type == oxc_ast::ast::ClassType::ClassExpression => return,
        None => (DYNAMIC_BASE_CALLEE.to_string(), CallTargetIdentity::Unknown),
    };
    collector
        .class_declaration_lines
        .push((class_id, import_line_at(&collector.line_starts, class.span.start as usize)));
    if record_namespace {
        record_class_namespace_facts(collector, class_id, class);
    }
    collector.function_calls.push(FunctionCall {
        caller: Some(class_name.to_string()),
        caller_id: Some(class_id),
        syntactic_caller: collector.current_syntactic_caller(),
        callee_binding_scope: collector.callee_binding_scope(&base),
        target_identity,
        callee: base,
        line: 0,
        offset: 0,
        is_callback: true,
        invocation: InvocationKind::Construct,
        static_arg: None,
        static_cwd: None,
    });
}

fn record_class_base_symbol_reference(
    collector: &mut ImportCollector,
    class_name: &str,
    class_id: CallableId,
    class: &Class<'_>,
) {
    let Some(base) = class.heritage_expression().and_then(simple_callee_name) else {
        return;
    };
    if collector.callee_shadows_import(&base) {
        return;
    }
    collector.symbol_references.push(FunctionCall {
        caller: Some(class_name.to_string()),
        caller_id: Some(class_id),
        syntactic_caller: collector.current_syntactic_caller(),
        callee_binding_scope: collector.callee_binding_scope(&base),
        callee: base,
        line: 0,
        offset: 0,
        is_callback: false,
        invocation: InvocationKind::Call,
        target_identity: CallTargetIdentity::Unknown,
        static_arg: None,
        static_cwd: None,
    });
}

fn record_inline_anonymous_subclass_new(
    collector: &mut ImportCollector,
    new: &NewExpression<'_>,
) -> bool {
    let Expression::ClassExpression(class) = new.callee.get_inner_expression() else {
        return false;
    };
    if class.id.is_some() || class.heritage_expression().and_then(simple_callee_name).is_none() {
        return false;
    }
    collector.function_calls.push(FunctionCall {
        caller: collector.current_function(),
        caller_id: collector.current_function_id(),
        syntactic_caller: collector.current_syntactic_caller(),
        static_cwd: None,
        callee: format!("<class@{}>", class.span.start),
        line: import_line_at(&collector.line_starts, new.span.start as usize),
        offset: new.span.start,
        is_callback: false,
        invocation: InvocationKind::Construct,
        target_identity: CallTargetIdentity::RepositoryFunction,
        callee_binding_scope: Some(collector.current_lexical_scope_id()),
        static_arg: new.arguments.first().and_then(static_path_argument),
    });
    true
}

fn visit_anonymous_subclass_expression<'a>(
    collector: &mut ImportCollector,
    class: &Class<'a>,
) -> bool {
    let Some(heritage) = class.heritage_expression() else {
        return false;
    };
    if simple_callee_name(heritage).is_none() && !collector.collect_value_flow {
        return false;
    }
    let name = format!("<class@{}>", class.span.start);
    let scope = collector.callable_scope_name(&name);
    let class_id = CallableId(class.span.start);
    collector.record_callable_binding_id(&name, class_id);
    collector.callable_scope_ids.insert((class_id, scope.clone()));
    let decorated_members = record_class_member_calls(collector, Some(&scope), class_id, class);
    record_class_base_construction_inner(collector, &scope, class_id, class, false);
    collector.callable_scopes.insert(scope.clone());
    collector.class_scopes.insert(scope);
    walk_class_with_scoped_methods(collector, &name, class_id, class, decorated_members);
    true
}
