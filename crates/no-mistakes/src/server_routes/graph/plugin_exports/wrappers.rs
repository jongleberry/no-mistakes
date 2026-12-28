use super::{forward, FileFacts, ImportResolution, PluginScope};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub(super) fn resolve(files: &mut HashMap<PathBuf, FileFacts>, resolver: &dyn ImportResolution) {
    let mut unknown = Vec::new();
    for (path, file) in files.iter() {
        for (name, (source, imported)) in &file.plugin_wrappers {
            if !is_wrapper(files, resolver, path, source, imported) {
                unknown.push((path.clone(), name.clone()));
            }
        }
    }
    for (path, name) in unknown {
        let file = files.get_mut(&path).unwrap();
        if name == "default" {
            file.plugin_scope = PluginScope::Unknown;
        } else if let Some(scope) = file.plugin_scopes.get_mut(&name) {
            *scope = PluginScope::Unknown;
        } else if let Some(mount) = file
            .plugin_mounts
            .iter_mut()
            .find(|m| m.wrapper_key == name)
        {
            mount.wrapper = Some(PluginScope::Unknown);
        }
    }
}

fn is_wrapper(
    files: &HashMap<PathBuf, FileFacts>,
    resolver: &dyn ImportResolution,
    path: &Path,
    source: &str,
    imported: &str,
) -> bool {
    let mut pending = vec![(path, source, imported)];
    let mut seen = HashSet::new();
    while let Some((parent, spec, name)) = pending.pop() {
        if spec == "fastify-plugin" && matches!(name, "default" | "fp" | "fastifyPlugin") {
            return true;
        }
        let Some(path) = resolver.resolve(spec, parent) else {
            continue;
        };
        let Some((path, file)) = files.get_key_value(&path) else {
            continue;
        };
        if !seen.insert((path, name)) {
            continue;
        }
        let local = file.exports.get(name).map_or(name, String::as_str);
        if let Some((next, imported)) = forward(file, name, local) {
            pending.push((path, next, imported));
        } else if name != "default" && !file.exports.contains_key(name) {
            for star in &file.plugin_stars {
                pending.push((path, star, name));
            }
        }
    }
    false
}
