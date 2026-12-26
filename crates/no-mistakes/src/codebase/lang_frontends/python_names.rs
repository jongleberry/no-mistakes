//! Follow Python bindings through the modules selected by the import resolver.
use super::super::facts::LangFactMap;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[path = "python_bindings.rs"]
mod bindings;

#[derive(Default)]
pub(super) struct Names {
    bindings: BTreeMap<String, (String, String)>,
    stars: Vec<String>,
    declared: BTreeSet<String>,
    uses: BTreeSet<(String, String)>,
    prefixes: BTreeSet<String>,
}

pub(super) type Modules = BTreeMap<PathBuf, BTreeMap<String, PathBuf>>;

pub(super) fn link(facts: &mut LangFactMap, names: &BTreeMap<PathBuf, Names>, modules: &Modules) {
    for (source, scope) in names {
        for (module, name) in &scope.uses {
            // Keep the existing reference surface (type-like names).
            if !facts.files[source].references.contains(name) {
                continue;
            }
            // A bare load can come from any star. Judge the candidates together.
            let mut pending = if module.is_empty() {
                scope
                    .stars
                    .iter()
                    .map(|star| (source, star, name))
                    .collect()
            } else {
                vec![(source, module, name)]
            };
            let mut seen = BTreeSet::new();
            let mut found = BTreeSet::new();
            while let Some((from, module, name)) = pending.pop() {
                let Some(target) = imported_file(facts, modules, from, module) else {
                    continue;
                };
                if !seen.insert((target, name)) {
                    continue;
                }
                let Some(next) = names.get(target) else {
                    continue;
                };
                if next.declared.contains(name) {
                    found.insert((target.clone(), name.clone()));
                } else if let Some((module, original)) = next.bindings.get(name) {
                    pending.push((target, module, original));
                } else if !name.starts_with('_') {
                    pending.extend(next.stars.iter().map(|module| (target, module, name)));
                }
            }
            if found.len() == 1 {
                for (target, original) in found {
                    if source != &target {
                        facts
                            .resolved_references
                            .entry(source.clone())
                            .or_default()
                            .entry(original)
                            .or_default()
                            .insert(target);
                    }
                }
            }
        }
    }
}

fn imported_file<'a>(
    facts: &'a LangFactMap,
    modules: &'a Modules,
    from: &Path,
    module: &str,
) -> Option<&'a PathBuf> {
    if let Some(path) = modules.get(from)?.get(module) {
        return Some(path);
    }
    // Relative imports in nested configured packages carry a path prefix.
    // These use the same exact index as import edges.
    let mut paths = facts
        .files_by_module
        .get(module)?
        .iter()
        .filter(|p| facts.files[*p].package == facts.files[from].package);
    let path = paths.next()?;
    paths.next().is_none().then_some(path)
}
