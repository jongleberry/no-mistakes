pub(super) fn eval_receiver_value(ctx: &ResolveContext<'_>, expr: &ValueExpression) -> CallbackValue {
    if ctx.depth >= 4 {
        return CallbackValue::UNKNOWN;
    }
    match expr {
        ValueExpression::Object(..)
        | ValueExpression::OpenObject(..)
        | ValueExpression::Array(..) => {
            if object_is_thenable(expr) {
                CallbackValue::OBJECT
            } else {
                CallbackValue::NON_THENABLE_OBJECT
            }
        }
        ValueExpression::Callable(_) => CallbackValue::FRESH_FUNCTION,
        ValueExpression::Null | ValueExpression::Undefined => CallbackValue::NULLISH,
        ValueExpression::Scalar(truthy) => CallbackValue::scalar(*truthy),
        ValueExpression::Named { name, scope, .. } => eval_named_receiver(ctx, name, *scope),
        ValueExpression::Nullish(left, right) => {
            let lv = eval_receiver_value(ctx, left);
            if lv.nullish {
                lv.non_nullish().union(eval_receiver_value(ctx, right))
            } else {
                lv
            }
        }
        ValueExpression::Either(left, right) | ValueExpression::Default(left, right) => {
            eval_receiver_value(ctx, left).union(eval_receiver_value(ctx, right))
        }
        ValueExpression::ShortCircuit(ShortCircuitOperator::Or, left, right) => {
            let lv = eval_receiver_value(ctx, left);
            if lv.nullish || lv.falsy_non_nullish {
                lv.only_truthy().union(eval_receiver_value(ctx, right))
            } else {
                lv
            }
        }
        ValueExpression::ShortCircuit(ShortCircuitOperator::And, left, right) => {
            let lv = eval_receiver_value(ctx, left);
            if lv.truthy {
                lv.only_falsy().union(eval_receiver_value(ctx, right))
            } else {
                lv
            }
        }
        ValueExpression::Awaited(inner) => eval_receiver_value(ctx, inner).awaited(),
        _ => CallbackValue::UNKNOWN,
    }
}

fn eval_named_receiver(
    ctx: &ResolveContext<'_>,
    name: &str,
    scope: Option<usize>,
) -> CallbackValue {
    if let Some(s) = scope {
        let imported_shadow_free = s != 0 || find_import_binding(ctx.ts, name).is_none();
        if imported_shadow_free {
            if is_reassigned_local(ctx.ts, name, s) || has_callable_mutation(ctx.ts, name, s) {
                return CallbackValue::UNKNOWN;
            }
            if exact_local_callable(ctx.ts, name, s).is_some() {
                return CallbackValue::FRESH_FUNCTION;
            }
            if let Some(expr) = local_binding_expr(ctx.ts, name, s) {
                let next = ResolveContext {
                    depth: ctx.depth + 1,
                    ..*ctx
                };
                return eval_receiver_value(&next, expr);
            }
            return CallbackValue::UNKNOWN;
        }
    }
    eval_imported_receiver(ctx, name, scope)
}

fn eval_imported_receiver(
    ctx: &ResolveContext<'_>,
    name: &str,
    scope: Option<usize>,
) -> CallbackValue {
    if matches!(scope, None | Some(0)) {
        if let Some(binding) = find_import_binding(ctx.ts, name) {
            if binding.kind == ImportedBindingKind::Namespace {
                return CallbackValue::OBJECT;
            }
        }
    }
    let Some((specifier, export)) = named_import(ctx.ts, name, scope) else {
        return CallbackValue::UNKNOWN;
    };
    let Some(target) = super::resolve_member::static_import_file(ctx.graph, ctx.file, specifier)
    else {
        return CallbackValue::UNKNOWN;
    };
    match lookup_exported_binding(ctx.graph, ctx.facts, target, export, 0) {
        ExportLookup::Namespace(_) => CallbackValue::OBJECT,
        ExportLookup::Target(def_file, local) => {
            let Some(def_ts) = usable_ts(ctx.facts, &def_file) else {
                return CallbackValue::UNKNOWN;
            };
            if ctx
                .mutated_exported_objects
                .contains(&(def_file.clone(), local.clone()))
                || is_reassigned_local(def_ts, &local, 0)
                || has_callable_mutation(def_ts, &local, 0)
            {
                return CallbackValue::UNKNOWN;
            }
            if exact_local_callable(def_ts, &local, 0).is_some()
                || (local == "default"
                    && def_ts.exported_functions.iter().any(|s| s == "default"))
            {
                return CallbackValue::OBJECT;
            }
            if let Some(expr) = local_binding_expr(def_ts, &local, 0) {
                let next = ResolveContext {
                    ts: def_ts,
                    file: &def_file,
                    depth: ctx.depth + 1,
                    ..*ctx
                };
                return eval_receiver_value(&next, expr);
            }
            CallbackValue::UNKNOWN
        }
        ExportLookup::Missing | ExportLookup::Ambiguous => CallbackValue::UNKNOWN,
    }
}
