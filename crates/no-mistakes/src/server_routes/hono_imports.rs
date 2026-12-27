use super::model::{FileFacts, ImportBinding, RouteSite};
use super::mounts::ResolvedMount;
use super::normalize::join_paths_for_matching;
use super::types::{Diagnostic, Severity};
use crate::codebase::ts_resolver::ImportResolution;
use no_mistakes_ts_analysis::server_routes_extract::model::{HonoArgument, HonoExport};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct ImportIndex<'a> {
    files: crate::fx::FxHashMap<&'a Path, crate::fx::FxHashMap<&'a str, &'a ImportBinding>>,
    #[cfg(any(test, feature = "test-instrumentation"))]
    pub(super) indexed_bindings: usize,
}

impl<'a> ImportIndex<'a> {
    pub(super) fn get(
        &mut self,
        path: &'a Path,
        file: &'a FileFacts,
        local: &str,
    ) -> Option<&'a ImportBinding> {
        let imports = self.files.entry(path).or_insert_with(|| {
            let mut imports = crate::fx::fx_map_with_capacity(file.imports.len());
            for import in &file.imports {
                #[cfg(any(test, feature = "test-instrumentation"))]
                {
                    self.indexed_bindings += 1;
                }
                // Preserve the first match for duplicate local names.
                imports.entry(import.local.as_str()).or_insert(import);
            }
            imports
        });
        imports.get(local).copied()
    }
}

// Hono overloads the first argument. Decide which calls selected a string
// only after the shared resolver can see the exporting module's facts.
pub(super) fn imported_routes<'a>(
    root: &Path,
    path: &'a Path,
    file: &'a FileFacts,
    facts: &'a HashMap<PathBuf, FileFacts>,
    imports: &mut ImportIndex<'a>,
    resolver: &dyn ImportResolution,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<RouteSite> {
    let mut routes = Vec::new();
    let mut paths: Vec<Option<&str>> = Vec::new();
    for group in &file.hono_imports {
        let member = group.member.as_deref();
        let value = imports
            .get(path, file, &group.local)
            .and_then(|import| resolve_export(path, import, member, facts, imports, resolver))
            .and_then(|(_, target, name)| target.hono_exports.get(name));
        let previous = group
            .previous
            .map_or(group.fallback.as_deref(), |i| paths[i]);
        use HonoArgument::{UseCall, Value, VerbCall};
        use HonoExport::{Handler, Path, PathBuilder};
        let (current, skip_selector) = match (group.argument, value) {
            (UseCall, Some(PathBuilder(Some(path)))) | (Value, Some(Path(path))) => {
                (Some(path.as_str()), group.select_only)
            }
            // Verb calls already warned during extraction, even for literal builders.
            (VerbCall, Some(PathBuilder(_))) => (None, false),
            (UseCall, Some(PathBuilder(None))) | (Value, None) => {
                diagnostics.push(Diagnostic {
                    severity: Severity::Warning,
                    affected_files: Default::default(),
                    file: super::source::relative_string(root, path),
                    line: group.sites[0].line,
                    message: "Cannot resolve Hono route path".into(),
                });
                (None, false)
            }
            (VerbCall | UseCall, _) | (Value, Some(Handler | PathBuilder(_))) => (previous, false),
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
pub(super) fn resolve_export<'a>(
    path: &Path,
    import: &'a ImportBinding,
    member: Option<&'a str>,
    facts: &'a HashMap<PathBuf, FileFacts>,
    imports: &mut ImportIndex<'a>,
    resolver: &dyn ImportResolution,
) -> Option<(&'a PathBuf, &'a FileFacts, &'a str)> {
    let mut target = resolver.resolve(&import.source, path)?;
    let mut name = member.unwrap_or(&import.imported);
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
            .and_then(|local| imports.get(path, file, local))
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
    imports: &mut ImportIndex<'a>,
    resolver: &dyn ImportResolution,
) -> Option<(&'a PathBuf, String)> {
    let (path, file) = facts.get_key_value(path)?;
    if let Some(import) = imports.get(path, file, local) {
        let (target, file, name) = resolve_export(path, import, None, facts, imports, resolver)?;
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
            file.route_bindings.contains(name) || file.route_mounts.contains_key(name)
        }
        _ => false,
    }
}

pub(super) fn resolve_mounts<'a>(
    imports: &mut ImportIndex<'a>,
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
    let mut expanded = HashSet::new();
    while let Some((path, index, line)) = pending.pop() {
        visited.insert((path, index));
        let file = &facts[path];
        let mount = &file.mounts[index];
        let Some((child_file, child)) = resolve_child(path, &mount.child, facts, imports, resolver)
        else {
            if !file.evidence_only {
                warn(path, line);
            }
            continue;
        };
        if let Some((parent, sites)) = facts[child_file].route_mounts.get_key_value(&child) {
            if expanded.insert((child_file, parent)) {
                pending.extend(sites.iter().map(|&(i, line)| (child_file, i, line)));
            }
        }
        mounts.push(ResolvedMount {
            parent_file: path.clone(),
            parent: mount.parent.clone(),
            child_file: child_file.clone(),
            child,
            prefix: mount.prefix.clone(),
            requires_parent: true,
        });
    }
    visited
}
