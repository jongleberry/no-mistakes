// Both the project import closure and the final graph use the same projection.
// Only paths supplied to an exported loader need cross-file binding resolution.
pub(crate) fn injected_dependencies<'a>(
    inputs: impl Iterator<Item = (&'a Path, &'a TsFileFacts)> + Clone,
    module: impl Fn(&Path, &str, ImportKind) -> Option<PathBuf>,
    resolve: impl Fn(&Path, &str) -> Option<PathBuf>,
) -> Vec<(PathBuf, PathBuf)> {
    use crate::codebase::dependencies::extract::CallTargetIdentity;
    if !inputs
        .clone()
        .any(|(_, facts)| !facts.namespaces.injected_paths.is_empty())
    {
        return Vec::new();
    }
    let files: HashMap<_, _> = inputs.clone().collect();
    let mut edges = Vec::new();
    for (path, facts) in inputs {
        let mut paths = std::collections::BTreeSet::new();
        let mut calls = HashMap::new();
        for call in facts.function_calls.iter().filter(|call| !call.is_callback) {
            let providers = calls
                .entry((&call.callee, call.callee_binding_scope))
                .or_insert_with(|| {
                    if call.target_identity == CallTargetIdentity::ModuleExport {
                        loader_providers(&files, &module, path, &call.callee, LoaderRole::Helper)
                    } else if !facts.namespaces.injected_paths.is_empty() {
                        vec![(path, call.callee.as_str())]
                    } else {
                        Vec::new()
                    }
                });
            for &(helper, name) in providers.iter() {
                for (owner, position, source) in &files[helper].namespaces.injected_paths {
                    if owner != name {
                        continue;
                    }
                    let arg = facts
                        .namespaces
                        .imported_arguments
                        .iter()
                        .find(|(at, index, _)| *at == call.offset && index == position);
                    if let Some((_, _, binding)) = arg {
                        let origins =
                            loader_providers(&files, &module, path, binding, LoaderRole::Callback);
                        if !origins.is_empty() {
                            paths.extend(origins.into_iter().map(|(origin, _)| (origin, source)));
                            continue;
                        }
                    }
                    paths.insert((path, source));
                }
            }
        }
        for (origin, source) in paths {
            if let Some(target) = resolve(origin, source) {
                edges.push((path.to_owned(), target));
            }
        }
    }
    edges
}

type LoaderFiles<'a> = HashMap<&'a Path, &'a TsFileFacts>;

fn loader_import<'a>(
    facts: &'a TsFileFacts,
    name: &'a str,
) -> Option<(&'a str, &'a str, ImportKind)> {
    use crate::codebase::dependencies::extract::ImportedBindingKind;
    let (head, member) = name.split_once('.').unwrap_or((name, ""));
    let binding = facts
        .imported_bindings
        .iter()
        .find(|b| !b.is_type_only && b.local == head)?;
    let export = match binding.kind {
        ImportedBindingKind::Namespace => member,
        _ if member.is_empty() => &binding.imported,
        _ => return None,
    };
    Some((&binding.specifier, export, ImportKind::Static))
}

enum LoaderRole {
    Helper,
    Callback,
}

// Explicit exports hide star exports. Keep all possible star providers and
// visit a (module, export) pair only once, even through a barrel cycle.
fn loader_providers<'a>(
    files: &LoaderFiles<'a>,
    module: &impl Fn(&Path, &str, ImportKind) -> Option<PathBuf>,
    path: &'a Path,
    name: &'a str,
    role: LoaderRole,
) -> Vec<(&'a Path, &'a str)> {
    let Some((source, export, kind)) = loader_import(files[path], name) else {
        return Vec::new();
    };
    // None requests the whole CommonJS value. Some("default") requests
    // its literal property, as in require("./reader").default.
    let esm = |key: &'a str| (key != "default" && !key.is_empty()).then_some(key);
    let mut pending = vec![(path, source, esm(export), kind)];
    let mut seen = HashSet::new();
    let mut providers = Vec::new();
    let mut opaque = Vec::new();
    while let Some((from, source, request, kind)) = pending.pop() {
        let name = request.unwrap_or("default");
        let Some(target) = module(from, source, kind) else {
            continue;
        };
        let Some((&file, &facts)) = files.get_key_value(target.as_path()) else {
            continue;
        };
        if !seen.insert((file, request)) {
            continue;
        }
        if let Some(item) = facts.exported_bindings.iter().find(|e| e.exported == name) {
            if let Some(source) = &item.specifier {
                pending.push((file, source, esm(&item.local), ImportKind::Static));
            } else if let Some((source, imported, kind)) = loader_import(facts, &item.local) {
                pending.push((file, source, esm(imported), kind));
            } else {
                providers.push((file, item.local.as_str()));
            }
        } else if facts.exported_functions.iter().any(|n| n == name) {
            providers.push((file, name));
        } else if name == "default" || facts.star_reexport_specifiers.is_empty() {
            let write = facts
                .namespaces
                .forwarded_loaders
                .iter()
                .rev()
                .find(|(key, _)| key.is_none() || key.as_deref() == request);
            if let Some((key, Some((source, member)))) = write {
                let next = if key.is_none() && member.is_none() {
                    request
                } else {
                    member.as_deref()
                };
                pending.push((file, source, next, ImportKind::Require));
            } else if matches!(role, LoaderRole::Callback) {
                opaque.push((file, name));
            }
        } else {
            for source in &facts.star_reexport_specifiers {
                pending.push((file, source, request, ImportKind::Static));
            }
        }
    }
    if providers.is_empty() {
        opaque
    } else {
        providers
    }
}

fn project_injected_paths(
    pass: &mut ImportPass,
    parsed: &ParsedImports<'_>,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    files: &GraphFiles,
    interner: &PathInterner,
) {
    let edges = injected_dependencies(
        parsed
            .iter()
            .map(|(path, facts, _)| (path.as_path(), *facts)),
        |path, source, kind| match pass.targets.get(path)?.get_for_kind(source, kind)? {
            ImportTarget::File(file) => Some(file.clone()),
            _ => None,
        },
        |path, source| {
            let classification =
                resolver.classify_import(source, path, workspace, files, ImportKind::Require);
            classification
                .resolver_path()
                .or_else(|| classification.workspace_path())
                .and_then(|target| files.visible_path(target))
                .map(Path::to_owned)
        },
    );
    for (path, target) in edges {
        pass.edges.push((
            NodeId::file_in(interner, &path),
            NodeId::file_in(interner, &target),
            EdgeKind::Require,
        ));
        pass.targets.entry(path).or_default().injected.push(target);
    }
}
