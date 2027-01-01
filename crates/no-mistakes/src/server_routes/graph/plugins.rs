use super::{relative_string, Diagnostic, FileFacts, Severity};
use crate::server_routes::model::FileFactsMap;
use crate::server_routes::{mounts::ResolvedMount, normalize::join_paths_for_matching};
use no_mistakes_ts_analysis::server_routes_extract::model::{
    PluginMount, PluginScope, UNRESOLVED_RECEIVER, UNRESOLVED_REGISTER,
};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub(super) struct Registration {
    pub source: PathBuf,
    pub target: super::plugin_exports::Target,
    pub plugin: PluginMount,
}

// Visit each bound registration once. An imported plugin in turn establishes
// ownership of its deferred registrations, even when imports form cycles.
pub(super) fn registrations(
    files: &FileFactsMap,
    mut targets: HashMap<(PathBuf, usize), super::plugin_exports::Target>,
    owned: &mut HashSet<(PathBuf, String)>,
    mut unresolved: impl FnMut(&Path, &PluginMount),
) -> Vec<Registration> {
    let mut pending = Vec::new();
    for (path, file) in files {
        for (i, plugin) in file.plugin_mounts.iter().enumerate() {
            if plugin.bound || owned.contains(&(path.clone(), plugin.parent.clone())) {
                pending.push((path, i));
            }
        }
    }
    let mut registrations = Vec::new();
    while let Some((source, i)) = pending.pop() {
        let plugin = &files[source].plugin_mounts[i];
        let Some(target) = targets.remove(&(source.clone(), i)) else {
            if !files[source].evidence_only {
                unresolved(source, plugin);
            }
            continue;
        };
        let (path, file) = files.get_key_value(&target.path).unwrap();
        if let Some(receiver) = &target.receiver {
            if owned.insert((path.clone(), receiver.clone())) {
                for (j, nested) in file.plugin_mounts.iter().enumerate() {
                    if !nested.bound && &nested.parent == receiver {
                        pending.push((path, j));
                    }
                }
            }
        }
        registrations.push(Registration {
            source: source.clone(),
            target,
            plugin: plugin.clone(),
        });
    }
    registrations
}

pub(super) fn mount(
    root: &Path,
    facts: &FileFactsMap,
    registrations: Vec<Registration>,
    mounts: &mut Vec<ResolvedMount>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<Vec<(PathBuf, String)>> {
    let mut seeds = Vec::new();
    for Registration {
        source,
        target,
        plugin,
    } in registrations
    {
        let super::plugin_exports::Target {
            path: target,
            receiver,
            scope,
        } = target;
        // An index may load siblings indirectly. Autoload already withholds
        // their local paths and records the loader as the omission source.
        if !plugin.bound
            && source != target
            && super::autoload::is_index(&source)
            && source.parent() == target.parent()
            && mounts
                .iter()
                .any(|m| m.child_file == target && m.prefix.is_none())
        {
            continue;
        }
        let child = &facts[&target];
        if child.evidence_only
            && child.autoloads.is_empty()
            && child.plugin_mounts.is_empty()
            && receiver.is_some()
        {
            continue;
        }
        let prefix = match scope {
            PluginScope::Parent => plugin.outer,
            PluginScope::Encapsulated => plugin
                .outer
                .zip(plugin.prefix)
                .map(|(outer, path)| join_paths_for_matching(&outer, &path)),
            PluginScope::Unknown => None,
        };
        let mut omitted = Vec::new();
        for binding in bindings(child) {
            let selected = receiver.as_ref() == Some(binding);
            if target == source && !selected {
                continue;
            }
            let prefix = prefix.clone().filter(|_| selected);
            if prefix.is_none() && (selected || !separate(child, binding)) {
                omitted.push((target.clone(), binding.clone()));
            }
            mounts.push(ResolvedMount {
                parent_file: source.clone(),
                parent: plugin.parent.clone(),
                child_file: target.clone(),
                child: binding.clone(),
                prefix,
                requires_parent: true,
            });
        }
        if receiver.is_none() || !omitted.is_empty() {
            seeds.push(omitted);
            let file = relative_string(root, &target);
            diagnostics.push(Diagnostic {
                severity: Severity::Warning,
                file: relative_string(root, &source),
                line: plugin.line,
                message: format!(
                    "{}. Omitted files: {file}",
                    if receiver.is_none() {
                        UNRESOLVED_RECEIVER
                    } else {
                        UNRESOLVED_REGISTER
                    }
                ),
                affected_files: [file].into(),
            });
        }
    }
    seeds
}

// Sibling exports have independent mounts. A private function needs evidence
// that a registration or a forwarded receiver supplies its path.
pub(super) fn separate(file: &FileFacts, binding: &String) -> bool {
    file.plugin_receiver.as_ref() == Some(binding)
        || file
            .exports
            .values()
            .any(|name| file.plugin_functions.get(name) == Some(binding))
        || file.mounted_receivers.contains(binding)
}

pub(super) fn bindings(file: &FileFacts) -> HashSet<&String> {
    file.routes
        .iter()
        .map(|site| &site.binding)
        .chain(file.autoloads.iter().map(|load| &load.parent))
        .chain(file.plugin_mounts.iter().map(|mount| &mount.parent))
        .collect()
}
