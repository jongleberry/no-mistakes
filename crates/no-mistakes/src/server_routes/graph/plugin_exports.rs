use super::{relative_string, Diagnostic, FileFacts, ImportResolution, Severity};
use crate::server_routes::model::FileFactsMap;
use no_mistakes_ts_analysis::server_routes_extract::model::UNRESOLVED_RECEIVER;
use no_mistakes_ts_analysis::server_routes_extract::model::{PluginMount, PluginScope};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

mod wrappers;

fn forward<'a>(file: &'a FileFacts, name: &str, local: &str) -> Option<(&'a String, &'a String)> {
    file.reexports.get(name).map(|(s, n)| (s, n)).or_else(|| {
        file.imports
            .iter()
            .find(|i| i.local == local && file.exports.contains_key(name))
            .map(|i| (&i.source, &i.imported))
    })
}

pub(super) struct Target {
    pub path: PathBuf,
    pub receiver: Option<String>,
    pub scope: PluginScope,
}

enum Selection {
    Loader,
    Plugin(Target),
}

// Resolve once before ownership discovery, so a barrel pointing at autoload
// contributes the same directory evidence as a direct import.
pub(super) fn resolve(
    files: &mut FileFactsMap,
    resolver: &dyn ImportResolution,
) -> HashMap<(PathBuf, usize), Target> {
    wrappers::resolve(files, resolver);
    let mut targets = HashMap::new();
    let mut loaders = HashMap::new();
    for (path, file) in files.iter() {
        let mut retained = 0;
        for (i, mount) in file.plugin_mounts.iter().enumerate() {
            match select(files, resolver, path, mount) {
                Some(Selection::Loader) => {
                    loaders.entry(path.clone()).or_insert_with(Vec::new).push(i);
                    continue;
                }
                Some(Selection::Plugin(target)) => {
                    targets.insert((path.clone(), retained), target);
                }
                None => {}
            }
            retained += 1;
        }
    }
    for (path, indices) in loaders {
        let file = files.get_mut(&path).unwrap();
        for i in indices.into_iter().rev() {
            let plugin = file.plugin_mounts.remove(i);
            let mut load = plugin.loader;
            load.parent = plugin.parent;
            file.autoloads.push(load);
        }
    }
    targets
}

fn select(
    files: &FileFactsMap,
    resolver: &dyn ImportResolution,
    source: &Path,
    mount: &PluginMount,
) -> Option<Selection> {
    if mount.imported.is_empty() {
        return None;
    }
    let first = if mount.source.is_empty() {
        source.to_owned()
    } else {
        resolver.resolve(&mount.source, source)?
    };
    let mut pending = vec![(first.clone(), mount.imported.clone())];
    let mut visited = HashSet::new();
    let mut found = None;
    while let Some((path, name)) = pending.pop() {
        if !visited.insert((path.clone(), name.clone())) {
            continue;
        }
        let file = files.get(&path)?;
        let local = file.exports.get(&name).unwrap_or(&name);
        let forward = forward(file, &name, local);
        if let Some((spec, imported)) = forward {
            if spec == "@fastify/autoload" && imported == "default" {
                return mount.wrapper.is_none().then_some(Selection::Loader);
            }
            if let Some(next) = resolver.resolve(spec, &path) {
                pending.push((next, imported.clone()));
                continue;
            }
        }
        let default = name == "default";
        let receiver = if default {
            file.plugin_receiver.clone()
        } else if mount.source.is_empty() || file.exports.contains_key(&name) {
            file.plugin_functions.get(local).cloned()
        } else {
            None
        };
        if !default
            && receiver.is_none()
            && !file.exports.contains_key(&name)
            && !file.plugin_stars.is_empty()
        {
            for spec in &file.plugin_stars {
                if let Some(next) = resolver
                    .resolve(spec, &path)
                    .filter(|p| files.contains_key(p))
                {
                    pending.push((next, name.clone()));
                }
            }
            continue;
        }
        if receiver.is_none() && !default && !file.exports.contains_key(&name) && forward.is_none()
        {
            continue;
        }
        if found.is_some() {
            return None;
        }
        let scope = if default {
            file.plugin_scope
        } else {
            file.plugin_scopes.get(local).copied().unwrap_or_default()
        };
        found = Some(Target {
            path,
            receiver,
            scope: mount.wrapper.unwrap_or(scope),
        });
    }
    // An opaque factory may take configuration from a module with unrelated routes.
    if mount.wrapper == Some(PluginScope::Unknown)
        && found
            .as_ref()
            .is_none_or(|target| target.receiver.is_none())
    {
        return None;
    }
    Some(Selection::Plugin(found.unwrap_or(Target {
        path: first,
        receiver: None,
        scope: PluginScope::Unknown,
    })))
}

pub(super) fn unresolved(
    root: &Path,
    modules: Option<&super::autoload::Modules<'_>>,
    resolver: &dyn ImportResolution,
    source: &Path,
    plugin: &PluginMount,
) -> Diagnostic {
    let spec = plugin.source.as_str();
    let local = spec.is_empty()
        || spec.starts_with(['.', '/', '#'])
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
