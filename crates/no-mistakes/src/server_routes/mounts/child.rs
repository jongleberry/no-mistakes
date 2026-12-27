use super::{FileFacts, HashMap, ImportBinding, ImportResolution, Path, PathBuf};

pub(super) fn resolve_child(
    path: &Path,
    file_facts: &FileFacts,
    child: &str,
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &dyn ImportResolution,
) -> Option<(PathBuf, String)> {
    if file_facts.bindings.contains_key(child) {
        return Some((path.to_path_buf(), child.to_string()));
    }
    let import = file_facts
        .imports
        .iter()
        .find(|import| import.local == child)?;
    let target = resolver.resolve(&import.source, path)?;
    let target_facts = facts.get(&target)?;
    if target_facts.evidence_only {
        return None;
    }
    let child = imported_binding(import, target_facts)?;
    Some((target, child))
}

fn imported_binding(import: &ImportBinding, facts: &FileFacts) -> Option<String> {
    if let Some(local) = facts.exports.get(&import.imported) {
        return Some(local.clone());
    }
    if import.imported != "default" && facts.bindings.contains_key(&import.imported) {
        return Some(import.imported.clone());
    }
    if let Some(local) = facts.exports.get(&import.local) {
        return Some(local.clone());
    }
    if facts.bindings.contains_key(&import.local) {
        return Some(import.local.clone());
    }
    if facts.exports.len() == 1 {
        return facts.exports.values().next().cloned();
    }
    None
}

pub(in crate::server_routes) fn commonjs_export(module: &FileFacts) -> Option<String> {
    let name = module.commonjs_export.as_ref()?;
    let router = module.evidence_only
        || module.bindings.contains_key(name)
        || module.routes.iter().any(|site| &site.binding == name)
        || module
            .commonjs_mounts
            .iter()
            .any(|site| &site.parent == name);
    router.then(|| name.clone())
}

// Forwarding explains which child a warning concerns. It cannot prove a mount.
pub(super) fn selected(
    target: Option<&PathBuf>,
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &dyn ImportResolution,
) -> bool {
    let mut pending = target.cloned().into_iter().collect::<Vec<_>>();
    let mut seen = std::collections::HashSet::new();
    while let Some(path) = pending.pop() {
        let Some(module) = facts.get(&path) else {
            continue;
        };
        if !module.evidence_only || module.commonjs_forwards.as_ref().is_some_and(Vec::is_empty) {
            return true;
        }
        if !seen.insert(path.clone()) {
            continue;
        }
        let reexports = module.reexports.values().map(|(source, _)| source);
        let aliases = module
            .imports
            .iter()
            .filter(|import| {
                module.exports.values().any(|name| name == &import.local)
                    || module.commonjs_export.as_ref() == Some(&import.local)
            })
            .map(|import| &import.source);
        pending.extend(
            module
                .commonjs_forwards
                .iter()
                .flatten()
                .chain(reexports)
                .chain(aliases)
                .filter_map(|source| resolver.resolve(source, &path)),
        );
    }
    false
}

// A factory-local router may only be reachable through its parent's mount.
// Never publish the intermediate path as an independent endpoint.
pub(super) fn emits_prefix(
    owner: Option<&FileFacts>,
    mount: &super::ResolvedMount,
    mounts: &[super::ResolvedMount],
    nested: bool,
) -> bool {
    let parent = &mount.parent;
    let nested = nested
        || owner.is_some_and(|file| {
            file.commonjs_export.as_ref() == Some(parent)
                || file
                    .express_factories
                    .values()
                    .any(|factory| factory.routers.contains(parent))
        });
    !nested
        || !mounts
            .iter()
            .any(|m| m.child_file == mount.parent_file && &m.child == parent)
}
