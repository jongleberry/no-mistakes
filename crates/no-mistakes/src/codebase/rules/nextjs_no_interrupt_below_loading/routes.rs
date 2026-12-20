use super::{DepGraph, FxHashMap, FxHashSet, Path, PathBuf};
use crate::codebase::check_facts::CheckFactMap;
use std::collections::BTreeSet;

pub(super) fn route_stem(file: &Path) -> Option<&str> {
    let ext = file.extension()?.to_str()?;
    matches!(ext, "tsx" | "ts" | "jsx" | "js")
        .then(|| file.file_stem()?.to_str())
        .flatten()
}

pub(super) fn boundary<'a>(
    file: &Path,
    apps: &[PathBuf],
    loading: &FxHashMap<&Path, &'a Path>,
) -> Option<&'a Path> {
    let parent = file.parent()?;
    let start = match route_stem(file)? {
        "page" => parent,
        // The segment layout wraps its own loading boundary.
        "layout" => parent.parent()?,
        _ => return None,
    };
    let app = apps.iter().find(|dir| parent.starts_with(dir))?;
    start
        .ancestors()
        .take_while(|dir| dir.starts_with(app))
        .find_map(|dir| loading.get(dir).copied())
}

pub(super) fn collect_failed_default_reexports<'a>(
    graph: &'a DepGraph,
    shared: &'a CheckFactMap,
    selected: &'a [PathBuf],
    failed: &mut BTreeSet<&'a Path>,
) {
    let mut queue: Vec<(&'a Path, &'a str)> = selected
        .iter()
        .map(|file| (file.as_path(), "default"))
        .collect();
    let mut seen: FxHashSet<(&'a Path, &'a str)> = FxHashSet::default();
    while let Some((file, name)) = queue.pop() {
        if !seen.insert((file, name)) {
            continue;
        }
        if graph.parse_error(file).is_some() {
            failed.insert(file);
            continue;
        }
        let Some(facts) = shared.ts.get(file) else {
            continue;
        };
        let ts = &facts.ts;
        for export in ts.exported_bindings.iter().filter(|e| e.exported == name) {
            if let Some(specifier) = export.specifier.as_deref() {
                if let Some(target) = graph.resolved_import_file(file, specifier) {
                    queue.push((target, export.local.as_str()));
                }
            } else {
                for binding in ts
                    .imported_bindings
                    .iter()
                    .filter(|b| !b.is_type_only && b.local == export.local)
                {
                    if let Some(target) = graph.resolved_import_file(file, &binding.specifier) {
                        queue.push((target, binding.imported.as_str()));
                    }
                }
            }
        }
    }
}
