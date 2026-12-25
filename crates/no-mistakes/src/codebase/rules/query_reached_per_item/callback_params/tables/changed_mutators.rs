fn has_builtin_mutator_call_path(
    ts: &TsFileFacts,
    name: &str,
    binding: usize,
    path: &[Option<&str>],
) -> bool {
    builtin_mutator_paths(ts, name, binding).any(|call_path| path_prefix(&call_path, path))
}

fn builtin_mutator_paths<'a>(
    ts: &'a TsFileFacts,
    name: &'a str,
    binding: usize,
) -> impl Iterator<Item = Vec<Option<String>>> + 'a {
    ts.value_flow.calls.iter().filter_map(move |call| {
        let ValueExpression::Member(base, method) = &call.callee else {
            return None;
        };
        let target_call = matches!(
            base.as_ref(),
            ValueExpression::Named { name: obj, scope: None, .. }
                if (obj == "Object"
                    && matches!(
                        method.as_str(),
                        "assign" | "defineProperty" | "defineProperties" | "setPrototypeOf"
                    ))
                    || (obj == "Reflect"
                        && matches!(method.as_str(), "set" | "defineProperty" | "setPrototypeOf"))
        );
        if !target_call {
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
    })
}

pub(in super::super) fn path_prefix(prefix: &[Option<String>], path: &[Option<&str>]) -> bool {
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
    out: &mut Vec<Vec<Option<String>>>,
) {
    if history.has_non_data_assignment {
        out.push(prefix.clone());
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
