use super::model::{FileFacts, RouteSite};
use super::normalize::join_paths_for_matching;
use super::types::{Diagnostic, Severity};
use crate::codebase::ts_resolver::ImportResolution;
use no_mistakes_ts_analysis::server_routes_extract::model::HonoExport;
use std::collections::HashMap;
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

pub(super) fn resolve_child(
    path: &Path,
    local: &str,
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &dyn ImportResolution,
) -> Option<(PathBuf, String)> {
    let (path, file, binding) =
        if let Some(file) = facts.get(path).filter(|f| f.bindings.contains_key(local)) {
            (path, file, local)
        } else {
            let (target, file, name) = resolve_export(path, local, facts, resolver)?;
            (target.as_path(), file, file.exports.get(name)?.as_str())
        };
    (file.bindings.get(binding)?.framework == super::Framework::Hono)
        .then(|| (path.to_owned(), binding.to_owned()))
}
