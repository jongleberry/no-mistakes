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
    lines: BTreeMap<(String, String), u32>,
    newlines: Vec<usize>,
    prefixes: BTreeSet<String>,
    relative: BTreeSet<String>,
}

impl Names {
    fn record(&mut self, binding: (String, String), offset: usize) {
        let line = self.newlines.partition_point(|end| *end < offset) + 1;
        self.lines.entry(binding).or_insert(line as u32);
    }
}

pub(super) type Modules = BTreeMap<PathBuf, BTreeMap<String, PathBuf>>;

pub(super) fn link(facts: &mut LangFactMap, names: &BTreeMap<PathBuf, Names>, modules: &Modules) {
    for (source, scope) in names {
        let mut captures = BTreeMap::new();
        for ((module, name), &line) in &scope.lines {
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
                let Some(target) = imported_file(facts, modules, names, from, module) else {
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
                        captures
                            .entry(original.clone())
                            .and_modify(|n: &mut u32| *n = (*n).min(line))
                            .or_insert(line);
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
        if let Some(file) = facts.files.get_mut(source) {
            file.capture_lines = captures;
        }
    }
}

fn imported_file<'a>(
    facts: &'a LangFactMap,
    modules: &'a Modules,
    names: &BTreeMap<PathBuf, Names>,
    from: &Path,
    module: &str,
) -> Option<&'a PathBuf> {
    if let Some(path) = modules.get(from)?.get(module) {
        return Some(path);
    }
    // Only follow a package attribute when its initializer loads the child.
    if let Some((parent, child)) = module.rsplit_once('.') {
        if let Some(package) = modules
            .get(from)?
            .get(parent)
            .filter(|p| p.ends_with("__init__.py"))
        {
            let dir = package.parent()?.join(child);
            let file = dir.with_extension("py");
            let init = dir.join("__init__.py");
            return modules
                .get(package)?
                .values()
                .find(|p| **p == file || **p == init);
        }
    }
    if !module.contains('/') && !names.get(from)?.relative.contains(module) {
        return None;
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
