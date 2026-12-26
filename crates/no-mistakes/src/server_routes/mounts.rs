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
    pub prefix: Option<String>,
}
pub fn resolve_mounts_with_resolver(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &dyn ImportResolution,
    mut warn: impl FnMut(&Path, usize),
) -> Vec<ResolvedMount> {
    let mut mounts = Vec::new();
    for (path, file_facts) in facts {
        for (index, mount) in file_facts.mounts.iter().enumerate() {
            let destination = if let Some(&line) = file_facts.hono_mount_lines.get(&index) {
                let child = super::hono_imports::resolve_child(path, &mount.child, facts, resolver);
                if child.is_none() && !file_facts.evidence_only {
                    warn(path, line);
                }
                child
            } else if !file_facts.evidence_only {
                child::resolve_child(path, file_facts, &mount.child, facts, resolver)
            } else {
                continue;
            };
            if let Some((child_file, child)) = destination {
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
    let mount_prefixes = if mount_prefixes.is_empty()
        && !mounts
            .iter()
            .any(|m| m.child_file == site.file && m.child == site.binding)
    {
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

mod child;

pub(super) fn mount_prefixes(
    file: &Path,
    binding: &str,
    facts: &HashMap<PathBuf, FileFacts>,
    mounts: &[ResolvedMount],
) -> Vec<RoutePaths> {
    let mut walk = MountPrefixWalk {
        facts,
        mounts,
        active_bindings: HashMap::new(),
        seen_states: HashSet::new(),
        out: Vec::new(),
    };
    walk.collect(file, binding, &RoutePaths::default(), 0);
    walk.out
}

struct MountPrefixWalk<'a> {
    facts: &'a HashMap<PathBuf, FileFacts>,
    mounts: &'a [ResolvedMount],
    active_bindings: HashMap<(PathBuf, String), usize>,
    seen_states: HashSet<(PathBuf, String, RoutePaths)>,
    out: Vec<RoutePaths>,
}

impl MountPrefixWalk<'_> {
    /// Returns the shallowest active ancestor depth that truncated this
    /// expansion, or `usize::MAX` when no active ancestor blocked it.
    fn collect(&mut self, file: &Path, binding: &str, suffix: &RoutePaths, depth: usize) -> usize {
        let binding_key = (file.to_path_buf(), binding.to_string());
        let state_key = (file.to_path_buf(), binding.to_string(), suffix.clone());
        if self.seen_states.contains(&state_key) {
            return usize::MAX;
        }
        if let Some(&active_depth) = self.active_bindings.get(&binding_key) {
            return active_depth;
        }
        self.active_bindings.insert(binding_key.clone(), depth);
        let mut min_blocked_depth = usize::MAX;
        for mount in self
            .mounts
            .iter()
            .filter(|mount| mount.child_file == file && mount.child == binding)
        {
            let Some(path) = &mount.prefix else { continue };
            let prefix = suffix.prepend(path);

            let parent = self
                .facts
                .get(&mount.parent_file)
                .and_then(|facts| facts.bindings.get(&mount.parent));
            // Koa copies child layers into the parent. Carry the parent's
            // prefix through every outer mount before emitting a path.
            let koa = parent.filter(|p| p.framework == super::Framework::KoaRouter);
            let prefix = match koa.and_then(|p| p.prefixes.last()) {
                Some(path) => prefix.prepend(path),
                None => prefix,
            };
            let nested =
                koa.is_some() || parent.is_some_and(|p| p.framework == super::Framework::Hono);
            if !nested
                || !self
                    .mounts
                    .iter()
                    .any(|m| m.child_file == mount.parent_file && m.child == mount.parent)
            {
                self.out.push(prefix.clone());
            }
            if let Some(parent) = parent.filter(|_| koa.is_none()) {
                self.out
                    .extend(parent.prefixes.iter().map(|path| prefix.prepend(path)));
            }
            let blocked = self.collect(&mount.parent_file, &mount.parent, &prefix, depth + 1);
            min_blocked_depth = min_blocked_depth.min(blocked);
        }
        self.active_bindings.remove(&binding_key);
        if min_blocked_depth >= depth {
            self.seen_states.insert(state_key);
            usize::MAX
        } else {
            min_blocked_depth
        }
    }
}
