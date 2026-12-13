// Resolve a helper's literal at its invocation site. In particular, a test
// supplying path => import(path) owns the base directory for that import.
fn project_injected_paths(
    pass: &mut ImportPass,
    parsed: &ParsedImports<'_>,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    files: &GraphFiles,
    interner: &PathInterner,
) {
    let helpers: HashMap<_, _> = parsed
        .iter()
        .filter(|(_, facts, _)| !facts.namespaces.injected_paths.is_empty())
        .map(|(path, facts, _)| (path.as_path(), *facts))
        .collect();
    if helpers.is_empty() {
        return;
    }
    for (path, facts, _) in parsed {
        let mut paths = std::collections::BTreeSet::new();
        let targets = pass.targets.get(*path);
        if let Some(local) = helpers.get(path.as_path()) {
            for (owner, position, source) in &local.namespaces.injected_paths {
                for call in facts.function_calls.iter().filter(|c| &c.callee == owner) {
                    let origin = loader_origin(path, facts, targets, call.offset, *position);
                    paths.insert((origin.to_owned(), source));
                }
            }
        }
        if let Some(targets) = targets {
            for binding in facts.imported_bindings.iter().filter(|b| !b.is_type_only) {
                let Some(ImportTarget::File(target)) = targets.get(&binding.specifier) else {
                    continue;
                };
                let Some(helper) = helpers.get(target.as_path()) else {
                    continue;
                };
                for (owner, position, source) in &helper.namespaces.injected_paths {
                    for call in &facts.function_calls {
                        if calls_injected_helper(call, binding, helper, owner) {
                            let origin =
                                loader_origin(path, facts, Some(targets), call.offset, *position);
                            paths.insert((origin.to_owned(), source));
                        }
                    }
                }
            }
        }
        for (origin, source) in paths {
            let classification = resolver.classify_import(source, &origin, workspace, files);
            let Some(target) = classification
                .resolver_path()
                .or_else(|| classification.workspace_path())
                .and_then(|target| files.visible_path(target))
            else {
                continue;
            };
            pass.targets
                .entry((*path).clone())
                .or_default()
                .injected
                .push(target.to_path_buf());
            pass.edges.push((
                NodeId::file_in(interner, path),
                NodeId::file_in(interner, target),
                EdgeKind::Require,
            ));
        }
    }
}

fn calls_injected_helper(
    call: &FunctionCall,
    binding: &crate::codebase::dependencies::extract::ImportedBinding,
    helper: &TsFileFacts,
    owner: &str,
) -> bool {
    use crate::codebase::dependencies::extract::ImportedBindingKind;
    let exported = |name: &str| {
        name == owner
            || helper.exported_bindings.iter().any(|item| {
                item.specifier.is_none() && item.local == owner && item.exported == name
            })
    };
    if call.is_callback {
        return false;
    }
    if binding.kind == ImportedBindingKind::Namespace {
        call.callee
            .strip_prefix(&binding.local)
            .and_then(|tail| tail.strip_prefix('.'))
            .is_some_and(exported)
    } else {
        call.callee == binding.local && exported(&binding.imported)
    }
}

fn loader_origin<'a>(
    caller: &'a Path,
    facts: &TsFileFacts,
    targets: Option<&'a FileImportTargets>,
    offset: u32,
    position: usize,
) -> &'a Path {
    let Some((_, _, name)) = facts
        .namespaces
        .imported_arguments
        .iter()
        .find(|(at, index, _)| *at == offset && *index == position)
    else {
        return caller;
    };
    let binding = facts
        .imported_bindings
        .iter()
        .find(|b| !b.is_type_only && b.local == *name);
    match binding.and_then(|b| targets?.get(&b.specifier)) {
        Some(ImportTarget::File(file)) => file,
        _ => caller,
    }
}
