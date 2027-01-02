fn is_global(origin: Origin<'_>, table: &ValueExpression) -> bool {
    match table {
        ValueExpression::Named {
            name, scope: None, ..
        } => {
            import_of(origin, name, None).is_none()
                && !matches!(
                    name.as_str(),
                    "this" | "globalThis" | "window" | "self" | "global"
                )
        }
        ValueExpression::Member(base, _) | ValueExpression::OpaqueMember(base) => {
            is_global(origin, base)
        }
        _ => false,
    }
}

fn is_platform_constructor(origin: Origin<'_>, callee: &ValueExpression) -> bool {
    let ValueExpression::Named {
        name, scope: None, ..
    } = callee
    else {
        return false;
    };
    import_of(origin, name, None).is_none()
        && matches!(
            name.as_str(),
            "Date"
                | "RegExp"
                | "URL"
                | "URLSearchParams"
                | "String"
                | "Number"
                | "Boolean"
                | "BigInt"
                | "Error"
        )
}

fn judge_iterated_foreign(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    name: &str,
    binding: usize,
    rev_path: &mut Vec<Option<String>>,
    out: &mut Choices,
) -> bool {
    let list = passed_inline::inline_iterator_param(scope, origin, name, binding)
        .filter(|(_, projection)| projection.is_empty())
        .map(|(receiver, _)| receiver)
        .or_else(|| {
            if origin
                .ts
                .table_calls
                .loop_paths
                .get(&binding)
                .is_some_and(|map| map.contains_key(name))
            {
                return None;
            }
            scope
                .file_index(origin)
                .iteration(origin.ts, binding, name)
                .map(|iter| &iter.value)
        });
    let Some(list) = list else {
        return false;
    };
    if rev_path.is_empty() && is_string_list(scope, origin, list) {
        return true;
    }
    let Some(members) = read::members(scope, origin, list) else {
        return false;
    };
    !members.is_empty()
        && members
            .iter()
            .all(|member| judge_package(scope, member.origin, &member.value, rev_path, out))
}

/// Built-in producers whose elements are always strings (`Object.keys(x)`,
/// `Object.getOwnPropertyNames(x)`, `text.split(",")`, `text.match(re)`).
fn is_string_list(scope: &TableScope<'_>, origin: Origin<'_>, list: &ValueExpression) -> bool {
    let Some(origin) = origin.deeper() else {
        return false;
    };
    match list {
        ValueExpression::Named {
            name,
            scope: Some(binding),
            ..
        } => {
            !super::changed::is_changed(scope, origin, name, *binding)
                && super::bound::grown_by(scope, origin, name, *binding)
                    .is_some_and(|added| added.is_empty())
                && super::bound::declared_value(scope, origin, name, *binding)
                    .is_some_and(|value| is_string_list(scope, origin, value))
        }
        ValueExpression::Call(start, end) => {
            if let Some(inner) = super::bound::same_members(scope, origin, *start, *end) {
                return is_string_list(scope, origin, inner);
            }
            let Some(call) = call_at(scope, origin, *start, *end) else {
                return false;
            };
            let ValueExpression::Member(base, method) = &call.callee else {
                return false;
            };
            if matches!(
                base.as_ref(),
                ValueExpression::Named {
                    name,
                    scope: None,
                    ..
                } if name == "Object" && import_of(origin, "Object", None).is_none()
            ) && matches!(method.as_str(), "keys" | "getOwnPropertyNames")
            {
                return true;
            }
            origin
                .ts
                .table_calls
                .string_list_calls
                .contains(&(*start, *end))
                && !scope.graph.call_sites_in_file(origin.file).iter().any(|site| {
                    site.offset == *start
                        && site.source_callee.as_ref() == call.source_callee
                        && site.target_nodes().next().is_some()
                })
        }
        _ => false,
    }
}

fn names_module(scope: &TableScope<'_>, specifier: &str) -> bool {
    let effect = scope.effect;
    effect
        .targets
        .iter()
        .chain(&effect.returned_executors)
        .chain(&effect.typed_executors)
        .any(|target| target.module == specifier)
        || effect
            .returned_members
            .iter()
            .any(|member| member.module == specifier)
}
