//! Follow Python bindings through the modules selected by the import resolver.
use super::super::facts::LangFactMap;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[path = "python_bindings.rs"]
mod bindings;
#[path = "python_exports.rs"]
mod exports;

#[derive(Default)]
pub(super) struct Names {
    imports: BTreeSet<String>,
    absolute: BTreeSet<String>,
    exports: exports::Exports,
    uncertain: BTreeSet<String>,
    bindings: BTreeMap<String, (String, String)>,
    stars: Vec<String>,
    // Position of the last explicit binding among the star imports.
    bound: BTreeMap<String, usize>,
    declared: BTreeSet<String>,
    lines: BTreeMap<(String, String), u32>,
    loads: Vec<(String, Vec<String>, u32)>,
    newlines: Vec<usize>,
    prefixes: BTreeSet<String>,
    relative: BTreeSet<String>,
}

impl Names {
    fn star_load(&mut self, name: &str, start: usize, offset: usize) {
        let line = self.newlines.partition_point(|end| *end < offset) + 1;
        self.loads
            .push((name.to_owned(), self.stars[start..].to_vec(), line as u32));
    }

    fn record(&mut self, binding: (String, String), offset: usize) {
        let line = self.newlines.partition_point(|end| *end < offset) + 1;
        self.lines.entry(binding).or_insert(line as u32);
    }
}

pub(super) type Modules = BTreeMap<PathBuf, BTreeMap<String, PathBuf>>;

pub(super) fn link(
    facts: &mut LangFactMap,
    names: &BTreeMap<PathBuf, Names>,
    modules: &Modules,
    gaps: &mut Vec<(PathBuf, String)>,
) {
    exports::gaps(names, modules, gaps);
    for (source, scope) in names {
        let mut captures = BTreeMap::new();
        let imports = scope
            .lines
            .iter()
            .map(|((module, name), line)| (name, std::slice::from_ref(module), *line, false));
        let loads = scope
            .loads
            .iter()
            .map(|(name, range, line)| (name, range.as_slice(), *line, true));
        for (name, providers, line, star) in imports.chain(loads) {
            // Keep the existing reference surface (type-like names).
            if !facts.files[source].references.contains(name) {
                continue;
            }
            let Some((target, original)) =
                declaration(facts, names, modules, source, providers, name, star)
            else {
                continue;
            };
            if source == &target {
                continue;
            }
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
        if let Some(file) = facts.files.get_mut(source) {
            file.capture_lines = captures;
        }
    }
}

// Python executes star imports in order. Try the last provider first, then
// earlier ones only if the later module doesn't export that name.
fn declaration(
    facts: &LangFactMap,
    names: &BTreeMap<PathBuf, Names>,
    modules: &Modules,
    source: &Path,
    providers: &[String],
    name: &str,
    star: bool,
) -> Option<(PathBuf, String)> {
    enum Step<'a> {
        Import(&'a Path, &'a str, &'a str, bool),
        Explicit(&'a Path, &'a str),
    }
    let mut pending: Vec<_> = providers
        .iter()
        .map(|module| Step::Import(source, module, name, star))
        .collect();
    let mut seen = BTreeSet::new();
    while let Some(step) = pending.pop() {
        match step {
            Step::Import(from, module, name, star) => {
                let target = imported_file(facts, modules, names, from, module)?;
                let next = names.get(target)?;
                if star && !next.exports.includes(name)? {
                    continue;
                }
                if !seen.insert((target, name)) {
                    continue;
                }
                if next.uncertain.contains("*") || next.uncertain.contains(name) {
                    return None;
                }
                let start = next.bound.get(name).copied().unwrap_or_default();
                if next.bound.contains_key(name) {
                    pending.push(Step::Explicit(target, name));
                }
                if !name.starts_with('_') {
                    pending.extend(
                        next.stars
                            .get(start..)?
                            .iter()
                            .map(|star| Step::Import(target, star, name, true)),
                    );
                }
            }
            Step::Explicit(target, name) => {
                let next = names.get(target)?;
                if next.declared.contains(name) {
                    return Some((target.to_owned(), name.to_owned()));
                }
                // A plain assignment also shadows any earlier import.
                let (module, original) = next.bindings.get(name)?;
                pending.push(Step::Import(target, module, original, false));
            }
        }
    }
    None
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
