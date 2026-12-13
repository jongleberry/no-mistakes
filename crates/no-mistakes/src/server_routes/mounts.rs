use crate::codebase::ts_resolver::ImportResolution;
use crate::server_routes::model::{FileFacts, ImportBinding, RouteSite};
use crate::server_routes::route_paths::RoutePaths;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
pub(super) mod test_support;

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ResolvedMount {
    pub parent_file: PathBuf,
    pub parent: String,
    pub child_file: PathBuf,
    pub child: String,
    pub prefix: String,
}
pub fn resolve_mounts_with_resolver(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &dyn ImportResolution,
) -> Vec<ResolvedMount> {
    let mut mounts = Vec::new();
    for (path, file_facts) in facts {
        for mount in &file_facts.mounts {
            if let Some((child_file, child)) =
                resolve_child(path, file_facts, &mount.child, facts, resolver)
            {
                mounts.push(ResolvedMount {
                    parent_file: path.clone(),
                    parent: mount.parent.clone(),
                    child_file,
                    child,
                    prefix: mount.prefix.clone(),
                });
            }
        }
    }
    mounts
}

pub(super) fn prefixes_for(
    site: &RouteSite,
    facts: &HashMap<PathBuf, FileFacts>,
    mounts: &[ResolvedMount],
) -> Vec<RoutePaths> {
    let own_prefixes = facts
        .get(&site.file)
        .and_then(|file| file.bindings.get(&site.binding))
        .map(|binding| binding.prefixes.clone())
        .filter(|prefixes| !prefixes.is_empty())
        .unwrap_or_else(|| vec![String::new()]);
    let mount_prefixes = mount_prefixes(&site.file, &site.binding, facts, mounts);
    let mount_prefixes = if mount_prefixes.is_empty() {
        vec![RoutePaths::default()]
    } else {
        mount_prefixes
    };
    let mut prefixes = Vec::new();
    for mount_prefix in &mount_prefixes {
        for own_prefix in &own_prefixes {
            prefixes.push(mount_prefix.append(own_prefix));
        }
    }
    prefixes.sort();
    prefixes.dedup();
    prefixes
}

fn resolve_child(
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

fn mount_prefixes(
    file: &Path,
    binding: &str,
    facts: &HashMap<PathBuf, FileFacts>,
    mounts: &[ResolvedMount],
) -> Vec<RoutePaths> {
    let mut walk = MountPrefixWalk {
        facts,
        mounts,
        active_bindings: HashSet::new(),
        seen_states: HashSet::new(),
        out: Vec::new(),
    };
    walk.collect(file, binding, &RoutePaths::default());
    walk.out
}

struct MountPrefixWalk<'a> {
    facts: &'a HashMap<PathBuf, FileFacts>,
    mounts: &'a [ResolvedMount],
    active_bindings: HashSet<(PathBuf, String)>,
    seen_states: HashSet<(PathBuf, String, RoutePaths)>,
    out: Vec<RoutePaths>,
}

impl MountPrefixWalk<'_> {
    fn collect(&mut self, file: &Path, binding: &str, suffix: &RoutePaths) -> bool {
        let binding_key = (file.to_path_buf(), binding.to_string());
        let state_key = (file.to_path_buf(), binding.to_string(), suffix.clone());
        if self.seen_states.contains(&state_key) {
            return false;
        }
        if !self.active_bindings.insert(binding_key.clone()) {
            return true;
        }
        let mut truncated_by_cycle = false;
        for mount in self
            .mounts
            .iter()
            .filter(|mount| mount.child_file == file && mount.child == binding)
        {
            let prefix = suffix.prepend(&mount.prefix);
            self.out.push(prefix.clone());
            if let Some(parent) = self
                .facts
                .get(&mount.parent_file)
                .and_then(|facts| facts.bindings.get(&mount.parent))
            {
                self.out.extend(
                    parent
                        .prefixes
                        .iter()
                        .map(|parent_prefix| prefix.prepend(parent_prefix)),
                );
            }
            truncated_by_cycle |= self.collect(&mount.parent_file, &mount.parent, &prefix);
        }
        self.active_bindings.remove(&binding_key);
        if !truncated_by_cycle {
            self.seen_states.insert(state_key);
        }
        truncated_by_cycle
    }
}
