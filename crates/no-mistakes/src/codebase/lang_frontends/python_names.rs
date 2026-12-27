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
    enqueues: BTreeMap<usize, (String, usize)>,
    workers: BTreeMap<usize, (String, usize)>,
    task_names: BTreeMap<String, String>,
    incomplete_calls: bool,
    functions: BTreeMap<String, usize>,
    classes: Vec<String>,
    nested: BTreeSet<String>,
    attributes: Vec<Attribute>,
    aliases: BTreeMap<String, String>,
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
    exports::gaps(facts, names, modules, gaps);
    for (source, scope) in names {
        let jobs = scope
            .enqueues
            .values()
            .map(|(job, line)| {
                let worker = match job.rsplit_once('.') {
                    Some((module, name)) => {
                        let providers = [module.to_owned()];
                        declaration(facts, names, modules, source, &providers, name, false)
                            .and_then(|(path, original)| {
                                names.get(&path)?.task_names.get(&original)
                            })
                    }
                    None => scope.task_names.get(job),
                };
                (worker.unwrap_or(job).clone(), *line)
            })
            .unzip();
        let file = facts.files.get_mut(source).expect("parsed Python file");
        (file.queue_enqueues, file.enqueue_lines) = jobs;
        (file.queue_workers, file.worker_lines) = scope.workers.values().cloned().unzip();
        let imports = scope.lines.iter().map(|((module, name), line)| {
            (source, name, std::slice::from_ref(module), *line, false)
        });
        let loads = scope
            .loads
            .iter()
            .map(|(name, range, line)| (source, name, range.as_slice(), *line, true));
        let ordinary = imports
            .chain(loads)
            .filter_map(|(from, name, providers, line, star)| {
                if !facts.files[source].references.contains(name) {
                    return None;
                }
                Some((
                    declaration(facts, names, modules, from, providers, name, star)?,
                    line,
                ))
            });
        let attributes = scope.attributes.iter().filter_map(|attr| {
            if !facts.files[source].references.contains(&attr.name) {
                return None;
            }
            Some((attr.resolve(facts, modules, names, source)?, attr.line))
        });
        let resolved: Vec<_> = ordinary.chain(attributes).collect();
        for ((target, original), line) in resolved {
            if source == &target {
                continue;
            }
            facts
                .reference_lines
                .entry(source.clone())
                .or_default()
                .entry(target.clone())
                .or_default()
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
                let Some((target, next)) = imported_file(facts, modules, names, from, module)
                    .and_then(|path| names.get_key_value(path))
                else {
                    if star {
                        continue;
                    }
                    return nested_class(facts, modules, names, from, module, name);
                };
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

include!("python_modules.rs");
