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
    ts.value_flow
        .calls
        .iter()
        .any(|call| builtin_mutator_target_path(call, name, binding).is_some_and(|p| p.is_empty()))
}

fn builtin_mutator_target_path(
    call: &crate::codebase::dependencies::extract::ValueCall,
    name: &str,
    binding: usize,
) -> Option<Vec<Option<String>>> {
    let ValueExpression::Member(base, method) = &call.callee else {
        return None;
    };
    let ValueExpression::Named { name: obj, scope: None, .. } = base.as_ref() else {
        return None;
    };
    if !matches!(
        (obj.as_str(), method.as_str()),
        ("Object", "assign" | "defineProperty" | "defineProperties" | "setPrototypeOf")
            | ("Reflect", "set" | "defineProperty" | "setPrototypeOf")
    ) {
        return None;
    }
    let mut expr = call.arguments.first()?;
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
                scope: Some(target_scope),
                ..
            } if target == name && *target_scope == binding => {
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
        let Some(target) = builtin_mutator_target_path(call, name, binding) else {
            return Vec::new();
        };
        match ts.table_calls.mutator_writes.get(&(call.offset, call.end)) {
            Some(keys) => keys.iter().map(|key| (target.clone(), key.clone())).collect(),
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
    histories(origin.ts, name, binding).any(|h| history_writes_member(h, path, member))
        || builtin_mutator_writes(origin.ts, name, binding).any(|(target, key)| {
            target.len() == path.len()
                && path_prefix(&target, path)
                && key.as_deref().is_none_or(|k| k == member)
        })
}

fn history_writes_member(
    history: &ValueMutationHistory,
    path: &[Option<&str>],
    member: &str,
) -> bool {
    let Some((first, rest)) = path.split_first() else {
        return history.has_non_data_assignment && assigned_touches(history, Some(member));
    };
    if history
        .dynamic
        .as_deref()
        .is_some_and(|child| history_writes_member(child, rest, member))
    {
        return true;
    }
    match first {
        Some(key) => history
            .members
            .get(*key)
            .is_some_and(|child| history_writes_member(child, rest, member)),
        None => history
            .members
            .values()
            .any(|child| history_writes_member(child, rest, member)),
    }
}

fn path_prefix(prefix: &[Option<String>], path: &[Option<&str>]) -> bool {
    prefix.len() <= path.len()
        && prefix
            .iter()
            .zip(path)
            .all(|(p, seg)| p.is_none() || p.as_deref() == *seg)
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

fn namespace_member_paths(
    ts: &TsFileFacts,
    local: &str,
    member: &str,
    writes: &NamespaceWrites,
) -> Vec<ExtendedWrite> {
    let mut paths = writes.dynamic.clone();
    for history in histories(ts, local, 0) {
        if let Some(child) = history.members.get(member) {
            collect_extended_paths(child, &mut Vec::new(), &mut paths);
        }
        if history.has_non_data_assignment && assigned_touches(history, Some(member)) {
            paths.push((Vec::new(), None));
        }
    }
    for (target, key) in &writes.builtins {
        if target.first().and_then(Option::as_deref) == Some(member) {
            paths.push((target[1..].to_vec(), key.clone()));
        } else if target.is_empty() && key.as_deref() == Some(member) {
            paths.push((Vec::new(), None));
        }
    }
    paths
}
