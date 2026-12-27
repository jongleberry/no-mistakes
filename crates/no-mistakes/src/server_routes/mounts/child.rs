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
    let Some((path, module)) = target.and_then(|path| facts.get_key_value(path)) else {
        return false;
    };
    !module.evidence_only
        || module.commonjs_forwards.iter().any(|source| {
            resolver
                .resolve(source, path)
                .and_then(|child| facts.get(&child))
                .is_some_and(|child| !child.evidence_only)
        })
}
