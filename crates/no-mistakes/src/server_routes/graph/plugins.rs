use super::{relative_string, Diagnostic, FileFacts, ImportResolution, Severity};
use crate::server_routes::{mounts::ResolvedMount, normalize::join_paths_for_matching};
use no_mistakes_ts_analysis::server_routes_extract::model::{
    PluginMount, PluginScope, UNRESOLVED_RECEIVER, UNRESOLVED_REGISTER,
};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub(super) struct Registration {
    pub source: PathBuf,
    pub target: PathBuf,
    pub plugin: PluginMount,
}

// Visit each bound registration once. An imported plugin in turn establishes
// ownership of its deferred registrations, even when imports form cycles.
pub(super) fn registrations(
    files: &HashMap<PathBuf, FileFacts>,
    resolver: &dyn ImportResolution,
    owned: &mut HashSet<PathBuf>,
    mut unresolved: impl FnMut(&Path, &PluginMount),
) -> Vec<Registration> {
    let mut pending = Vec::new();
    for (path, file) in files.iter() {
        for plugin in &file.plugin_mounts {
            if plugin.bound
                || (owned.contains(path) && file.plugin_receiver.as_ref() == Some(&plugin.parent))
            {
                pending.push((path, plugin));
            }
        }
    }
    let mut registrations = Vec::new();
    while let Some((source, plugin)) = pending.pop() {
        let Some((target, file)) = resolver
            .resolve(&plugin.source, source)
            .and_then(|path| files.get_key_value(&path))
        else {
            if plugin.bound && !files[source].evidence_only {
                unresolved(source, plugin);
            }
            continue;
        };
        registrations.push(Registration {
            source: source.clone(),
            target: target.clone(),
            plugin: plugin.clone(),
        });
        if owned.insert(target.clone()) {
            for nested in &file.plugin_mounts {
                if !nested.bound && file.plugin_receiver.as_ref() == Some(&nested.parent) {
                    pending.push((target, nested));
                }
            }
        }
    }
    registrations
}

pub(super) fn unresolved(
    root: &Path,
    modules: Option<&super::autoload::Modules<'_>>,
    resolver: &dyn ImportResolution,
    source: &Path,
    plugin: &PluginMount,
) -> Diagnostic {
    let spec = plugin.source.as_str();
    let local = spec.starts_with(['.', '/', '#'])
        || resolver.matches_paths_alias(spec, source)
        || modules.is_some_and(|m| {
            m.session
                .workspace(root)
                .recognizes_specifier_from(spec, source)
        });
    let file = relative_string(root, source);
    Diagnostic {
        severity: Severity::Warning,
        affected_files: local.then(|| file.clone()).into_iter().collect(),
        file,
        line: plugin.line,
        message: UNRESOLVED_RECEIVER.into(),
    }
}

pub(super) fn mount(
    root: &Path,
    facts: &HashMap<PathBuf, FileFacts>,
    registrations: Vec<Registration>,
    mounts: &mut Vec<ResolvedMount>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for Registration {
        source,
        target,
        plugin,
    } in registrations
    {
        // An index may load siblings indirectly. Autoload already withholds
        // their local paths and records the loader as the omission source.
        if !plugin.bound
            && super::autoload::is_index(&source)
            && source.parent() == target.parent()
            && mounts
                .iter()
                .any(|m| m.child_file == target && m.prefix.is_none())
        {
            continue;
        }
        let child = &facts[&target];
        if child.evidence_only && child.autoloads.is_empty() {
            continue;
        }
        let prefix = match child.plugin_scope {
            PluginScope::Parent => plugin.outer,
            PluginScope::Encapsulated => plugin
                .outer
                .zip(plugin.prefix)
                .map(|(outer, path)| join_paths_for_matching(&outer, &path)),
            PluginScope::Unknown => None,
        };
        let mut omitted = false;
        for binding in bindings(child) {
            let prefix = prefix
                .clone()
                .filter(|_| child.plugin_receiver.as_ref() == Some(binding));
            omitted |= prefix.is_none();
            mounts.push(ResolvedMount {
                parent_file: source.clone(),
                parent: plugin.parent.clone(),
                child_file: target.clone(),
                child: binding.clone(),
                prefix,
                requires_parent: true,
            });
        }
        if omitted {
            let file = relative_string(root, &target);
            diagnostics.push(Diagnostic {
                severity: Severity::Warning,
                file: relative_string(root, &source),
                line: plugin.line,
                message: format!("{UNRESOLVED_REGISTER}. Omitted files: {file}"),
                affected_files: [file].into(),
            });
        }
    }
}

// A static child mount still loses its public path when its parent is omitted.
// Follow only Fastify mounts, preserving the originating line and stopping cycles.
pub(super) fn propagate(root: &Path, mounts: &[ResolvedMount], diagnostics: &mut [Diagnostic]) {
    if !diagnostics.iter().any(|d| !d.affected_files.is_empty()) {
        return;
    }
    let mut children = HashMap::<_, Vec<_>>::new();
    for mount in mounts.iter().filter(|m| m.prefix.is_some()) {
        children
            .entry(relative_string(root, &mount.parent_file))
            .or_default()
            .push(relative_string(root, &mount.child_file));
    }
    for diagnostic in diagnostics {
        let mut pending: Vec<_> = diagnostic.affected_files.iter().cloned().collect();
        let mut added = std::collections::BTreeSet::new();
        while let Some(parent) = pending.pop() {
            for child in children.get(&parent).into_iter().flatten() {
                if diagnostic.affected_files.insert(child.clone()) {
                    added.insert(child.as_str());
                    pending.push(child.clone());
                }
            }
        }
        for child in added {
            diagnostic.message.push_str(", ");
            diagnostic.message.push_str(child);
        }
    }
}

pub(super) fn bindings(file: &FileFacts) -> HashSet<&String> {
    file.routes
        .iter()
        .map(|site| &site.binding)
        .chain(file.autoloads.iter().map(|load| &load.parent))
        .chain(file.plugin_mounts.iter().map(|mount| &mount.parent))
        .collect()
}
