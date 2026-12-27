fn call_target_identity(
    file: &CallableFileIndex,
    call: &crate::codebase::dependencies::extract::FunctionCall,
    callee: &str,
) -> crate::codebase::dependencies::extract::CallTargetIdentity {
    let binding = callee
        .split_once('.')
        .map_or(callee, |(binding, _)| binding);
    if callee == call.callee {
        if !file.awaited.is_empty() && awaited_binding(file, call, binding).is_some() {
            return CallTargetIdentity::ModuleExport;
        }
        return call.target_identity;
    }
    if file.imported.contains_key(binding) {
        crate::codebase::dependencies::extract::CallTargetIdentity::ModuleExport
    } else if resolve_local_call_scope(
        call.caller.as_deref(),
        call.callee_binding_scope,
        callee,
        &file.known_scopes,
        &file.class_scopes,
    )
    .is_some()
    {
        crate::codebase::dependencies::extract::CallTargetIdentity::RepositoryFunction
    } else if matches!(binding, "globalThis" | "window" | "self" | "global" | "Bun")
        && !binding_declared_in_scope_chain(file, call.callee_binding_scope, binding)
    {
        crate::codebase::dependencies::extract::CallTargetIdentity::Global
    } else {
        crate::codebase::dependencies::extract::CallTargetIdentity::Unknown
    }
}

fn binding_declared_in_scope_chain(
    file: &CallableFileIndex,
    mut scope: Option<usize>,
    binding: &str,
) -> bool {
    while let Some(current) = scope {
        if scoped_name(&file.binding_declared_at, current, binding).is_some() {
            return true;
        }
        scope = file.lexical_scope_parents.get(&current).copied().flatten();
    }
    false
}

/// Resolves an unqualified name through lexical parent scopes, matching the
/// existing import-reachability scope behavior without another AST pass.
fn resolve_local_call_scope<'a>(
    caller: Option<&str>,
    _binding_scope: Option<usize>,
    target_function: &str,
    known: &'a FxHashSet<String>,
    class_scopes: &FxHashSet<String>,
) -> Option<&'a str> {
    let binding = target_function
        .split_once('.')
        .map_or(target_function, |(binding, _)| binding);
    if target_function.contains('.') && known.contains(binding) && !class_scopes.contains(binding) {
        return None;
    }
    let mut scope = caller;
    while let Some(current) = scope {
        let candidate = format!("{current}/{target_function}");
        if known.contains(candidate.as_str()) {
            return known.get(candidate.as_str()).map(String::as_str);
        }
        let member = target_function.replace('.', "/");
        let candidate = format!("{current}/{member}");
        if known.contains(candidate.as_str()) {
            return known.get(candidate.as_str()).map(String::as_str);
        }
        scope = current.rsplit_once('/').map(|(parent, _)| parent);
    }
    known.get(target_function).map(String::as_str).or_else(|| {
        known
            .get(target_function.replace('.', "/").as_str())
            .map(String::as_str)
    })
}
