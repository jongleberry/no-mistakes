pub(in super::super) type ExtendedWrite = (Vec<Option<String>>, Option<String>);

fn has_builtin_mutator_call_path(
    ts: &TsFileFacts,
    name: &str,
    binding: usize,
    path: &[Option<&str>],
) -> bool {
    builtin_mutator_writes(ts, name, binding)
        .any(|(target, key)| matches_path(&target, key.as_deref(), path))
}

pub(in super::super) fn has_direct_builtin_mutator(
    ts: &TsFileFacts,
    name: &str,
    binding: usize,
) -> bool {
    ts.value_flow.calls.iter().any(|call| {
        builtin_mutator_target_path(ts, call, name, binding).is_some_and(|p| p.is_empty())
    })
}

fn is_imported_name(ts: &TsFileFacts, name: &str) -> bool {
    ts.imported_bindings
        .iter()
        .any(|b| !b.is_type_only && b.local == name)
        || ts.table_calls.import_equals.contains_key(name)
}

fn builtin_mutator_target_path(
    ts: &TsFileFacts,
    call: &no_mistakes_core::codebase::dependencies::extract::ValueCall,
    name: &str,
    binding: usize,
) -> Option<Vec<Option<String>>> {
    let ValueExpression::Member(base, method) = &call.callee else {
        return None;
    };
    let ValueExpression::Named {
        name: obj,
        scope: None,
        ..
    } = base.as_ref()
    else {
        return None;
    };
    if !matches!(
        (obj.as_str(), method.as_str()),
        (
            "Object",
            "assign" | "defineProperty" | "defineProperties" | "setPrototypeOf"
        ) | ("Reflect", "set" | "defineProperty" | "setPrototypeOf")
    ) {
        return None;
    }
    let expr = call.arguments.first()?;
    target_path_from_expr(ts, expr, name, binding)
}

fn member_array_mutator_target_path(
    ts: &TsFileFacts,
    call: &no_mistakes_core::codebase::dependencies::extract::ValueCall,
    name: &str,
    binding: usize,
) -> Option<Vec<Option<String>>> {
    let ValueExpression::Member(receiver, method) = &call.callee else {
        return None;
    };
    if !matches!(method.as_str(), "push" | "unshift" | "splice" | "fill") {
        return None;
    }
    target_path_from_expr(ts, receiver, name, binding).filter(|path| !path.is_empty())
}

fn target_path_from_expr(
    ts: &TsFileFacts,
    mut expr: &ValueExpression,
    name: &str,
    binding: usize,
) -> Option<Vec<Option<String>>> {
    let mut rev = Vec::new();
    loop {
        match expr {
            ValueExpression::Member(obj, key) => {
                rev.push(Some(key.clone()));
                expr = obj.as_ref();
            }
            ValueExpression::OpaqueMember(obj) => {
                rev.push(None);
                expr = obj.as_ref();
            }
            ValueExpression::Named {
                name: target,
                scope,
                ..
            } if target == name
                && (*scope == Some(binding)
                    || (binding == 0 && scope.is_none() && is_imported_name(ts, name))) =>
            {
                rev.reverse();
                return Some(rev);
            }
            _ => return None,
        }
    }
}

fn builtin_mutator_writes<'a>(
    ts: &'a TsFileFacts,
    name: &'a str,
    binding: usize,
) -> impl Iterator<Item = ExtendedWrite> + 'a {
    ts.value_flow.calls.iter().flat_map(move |call| {
        let Some(target) = builtin_mutator_target_path(ts, call, name, binding)
            .or_else(|| member_array_mutator_target_path(ts, call, name, binding))
        else {
            return Vec::new();
        };
        match ts.table_calls.mutator_writes.get(&(call.offset, call.end)) {
            Some(keys) => keys
                .iter()
                .map(|key| (target.clone(), key.clone()))
                .collect(),
            None => vec![(target, None)],
        }
    })
}

pub(in super::super) fn matches_path(
    target: &[Option<String>],
    key: Option<&str>,
    path: &[Option<&str>],
) -> bool {
    if !path_prefix(target, path) {
        return false;
    }
    match path.get(target.len()).copied() {
        None => true,
        Some(next) => key.is_none() || next.is_none() || key == next,
    }
}

pub(super) fn extends_member(
    origin: Origin<'_>,
    name: &str,
    binding: usize,
    path: &[Option<&str>],
    member: &str,
) -> bool {
    let mut full = Vec::with_capacity(path.len() + 1);
    full.extend_from_slice(path);
    full.push(Some(member));
    histories(origin.ts, name, binding).any(|h| history_extends(h, path, Some(member)))
        || builtin_mutator_writes(origin.ts, name, binding).any(|(target, key)| {
            target.len() <= path.len() && matches_path(&target, key.as_deref(), &full)
        })
}

fn path_prefix(prefix: &[Option<String>], path: &[Option<&str>]) -> bool {
    prefix.len() <= path.len()
        && prefix
            .iter()
            .zip(path)
            .all(|(p, seg)| p.is_none() || seg.is_none() || p.as_deref() == *seg)
}

fn assigned_touches(history: &ValueMutationHistory, segment: Option<&str>) -> bool {
    history.assigned.as_deref().is_some_and(|own| {
        own.dynamic.is_some()
            || match segment {
                Some(key) => own.members.contains_key(key),
                None => !own.members.is_empty(),
            }
    })
}

fn collect_extended_paths(
    history: &ValueMutationHistory,
    prefix: &mut Vec<Option<String>>,
    out: &mut Vec<ExtendedWrite>,
) {
    if history.has_non_data_assignment {
        out.push((prefix.clone(), None));
    }
    for (key, child) in &history.members {
        prefix.push(Some(key.clone()));
        collect_extended_paths(child, prefix, out);
        prefix.pop();
    }
    if let Some(child) = history.dynamic.as_deref() {
        prefix.push(None);
        collect_extended_paths(child, prefix, out);
        prefix.pop();
    }
}
