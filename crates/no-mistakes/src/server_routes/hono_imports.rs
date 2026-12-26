use super::model::{FileFacts, RouteSite};
use super::mounts::ResolvedMount;
use super::normalize::join_paths_for_matching;
use super::types::{Diagnostic, Severity};
use crate::codebase::ts_resolver::ImportResolution;
use no_mistakes_ts_analysis::server_routes_extract::model::HonoExport;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

// Hono overloads the first argument. Decide which calls selected a string
// only after the shared resolver can see the exporting module's facts.
pub(super) fn imported_routes(
    root: &Path,
    path: &Path,
    file: &FileFacts,
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &dyn ImportResolution,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<RouteSite> {
    let mut routes = Vec::new();
    let mut paths: Vec<Option<&str>> = Vec::new();
    for group in &file.hono_imports {
        let value = resolve_export(path, &group.local, facts, resolver)
            .and_then(|(_, target, name)| target.hono_exports.get(name));
        let (current, skip_selector) = match value {
            Some(HonoExport::Path(value)) => (Some(value.as_str()), group.select_only),
            Some(HonoExport::Handler) => {
                let current = group
                    .previous
                    .map_or(group.fallback.as_deref(), |i| paths[i]);
                (current, false)
            }
            None => {
                diagnostics.push(Diagnostic {
                    severity: Severity::Warning,
                    file: super::source::relative_string(root, path),
                    line: group.sites[0].line,
                    message: "Cannot resolve Hono route path".into(),
                });
                (None, false)
            }
        };
        paths.push(current);
        if let Some(current) = current {
            let full = join_paths_for_matching(&group.prefix, current);
            for mut site in group.sites.iter().skip(usize::from(skip_selector)).cloned() {
                site.raw_path.clone_from(&full);
                site.path.clone_from(&full);
                routes.push(site);
            }
        }
    }
    routes
}

// Keep the exported name with its module. A barrel can forward several
// distinct names through the same file, including back through itself.
fn resolve_export<'a>(
    path: &Path,
    local: &str,
    facts: &'a HashMap<PathBuf, FileFacts>,
    resolver: &dyn ImportResolution,
) -> Option<(&'a PathBuf, &'a FileFacts, &'a str)> {
    let import = facts.get(path)?.imports.iter().find(|i| i.local == local)?;
    let mut target = resolver.resolve(&import.source, path)?;
    let mut name = import.imported.as_str();
    let mut seen = std::collections::HashSet::new();
    loop {
        let (path, file) = facts.get_key_value(&target)?;
        if !seen.insert((path, name)) {
            return None;
        }
        if let Some((source, imported)) = file.reexports.get(name) {
            target = resolver.resolve(source, path)?;
            name = imported;
        } else if let Some(import) = file
            .exports
            .get(name)
            .and_then(|local| file.imports.iter().find(|i| &i.local == local))
        {
            target = resolver.resolve(&import.source, path)?;
            name = &import.imported;
        } else {
            return Some((path, file, name));
        }
    }
}

fn resolve_child<'a>(
    path: &Path,
    local: &str,
    facts: &'a HashMap<PathBuf, FileFacts>,
    resolver: &dyn ImportResolution,
) -> Option<(&'a PathBuf, String)> {
    let (path, file) = facts.get_key_value(path)?;
    if file.imports.iter().any(|import| import.local == local) {
        let (target, file, name) = resolve_export(path, local, facts, resolver)?;
        let binding = file.exports.get(name)?;
        is_app(file, binding).then(|| (target, binding.clone()))
    } else {
        is_app(file, local).then(|| (path, local.to_owned()))
    }
}

fn is_app(file: &FileFacts, name: &str) -> bool {
    match file.bindings.get(name).map(|b| b.framework) {
        Some(super::Framework::Hono) => true,
        None | Some(super::Framework::Heuristic) => {
            file.filtered_route_bindings.contains(name)
                || file.routes.iter().any(|site| site.binding == name)
                || file
                    .route_mount_lines
                    .keys()
                    .any(|&i| file.mounts[i].parent == name)
        }
        _ => false,
    }
}

pub(super) fn resolve_mounts<'a>(
    facts: &'a HashMap<PathBuf, FileFacts>,
    resolver: &dyn ImportResolution,
    mut warn: impl FnMut(&Path, usize),
    mounts: &mut Vec<ResolvedMount>,
) -> HashSet<(&'a PathBuf, usize)> {
    let mut pending = Vec::new();
    for (path, file) in facts {
        for (&index, &line) in &file.hono_mount_lines {
            pending.push((path, index, line));
        }
    }
    // A factory-built router has no constructor evidence. Only follow its
    // .route calls as Hono mounts once a Hono parent has reached it.
    let mut visited = HashSet::new();
    while let Some((path, index, line)) = pending.pop() {
        if !visited.insert((path, index)) {
            continue;
        }
        let file = &facts[path];
        let mount = &file.mounts[index];
        let Some((child_file, child)) = resolve_child(path, &mount.child, facts, resolver) else {
            if !file.evidence_only {
                warn(path, line);
            }
            continue;
        };
        let file = &facts[child_file];
        for (&i, &line) in &file.route_mount_lines {
            if file.mounts[i].parent == child {
                pending.push((child_file, i, line));
            }
        }
        mounts.push(ResolvedMount {
            parent_file: path.clone(),
            parent: mount.parent.clone(),
            child_file: child_file.clone(),
            child,
            prefix: mount.prefix.clone(),
            hono: true,
        });
    }
    visited
}
