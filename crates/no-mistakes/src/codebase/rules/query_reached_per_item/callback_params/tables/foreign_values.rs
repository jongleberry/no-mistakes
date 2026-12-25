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
                | "Map"
                | "Set"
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
    let Some(members) = read::members(scope, origin, list) else {
        return false;
    };
    !members.is_empty()
        && members
            .iter()
            .all(|member| judge_package(scope, member.origin, &member.value, rev_path, out))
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
