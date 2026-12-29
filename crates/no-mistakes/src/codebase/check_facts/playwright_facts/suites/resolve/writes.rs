use super::super::layers::{LayerId, ObjectBinding};
use super::super::SuiteOptions;
use super::{follow, Binding, CheckFileFacts, FileIdMap, PlaywrightModuleResolution, Value};
use crate::fx::{fx_map, fx_set, FxHashMap};
use no_mistakes_ts_facts::extract::ImportKind;
use std::path::PathBuf;

#[derive(Default)]
pub(in super::super::super) struct Write {
    pub(in super::super) bases: Vec<String>,
    pub(in super::super) may_replace_page: bool,
}

pub(in super::super::super) type Writes = FxHashMap<LayerId, Write>;

pub(in super::super) struct Scope<'a> {
    pub(in super::super) modules: &'a PlaywrightModuleResolution,
    // None only while finding the declaration behind a written import.
    pub(in super::super) writes: Option<&'a Writes>,
}

impl Scope<'_> {
    pub(super) fn local_write<'a>(
        &self,
        file: &'a CheckFileFacts,
        name: &str,
    ) -> Option<&'a Write> {
        self.writes?;
        let Binding::WrittenImport(entries) = file.visits.as_ref()?.bindings.get(name)? else {
            return None;
        };
        entries.get(&None)
    }

    pub(super) fn written_object(&self, local: &Write, target: Option<ObjectBinding>) -> Value {
        let mut bases = local.bases.clone();
        let mut may_replace_page = local.may_replace_page;
        let id = target.and_then(|object| {
            may_replace_page |= object.may_replace_page;
            add_candidates(&mut bases, object.options);
            object.id
        });
        if let Some(write) = id.as_ref().and_then(|id| self.writes?.get(id)) {
            may_replace_page |= write.may_replace_page;
            bases.extend_from_slice(&write.bases);
        }
        bases.sort_unstable();
        bases.dedup();
        Value::Object(ObjectBinding {
            id,
            may_replace_page,
            options: SuiteOptions::Unreadable(bases),
        })
    }

    pub(super) fn object(&self, object: &ObjectBinding) -> Value {
        let mut object = object.clone();
        if let Some(write) = object.id.as_ref().and_then(|id| self.writes?.get(id)) {
            object.may_replace_page |= write.may_replace_page;
            object.options = SuiteOptions::Unreadable(write.bases.clone());
        }
        Value::Object(object)
    }
}

fn add_candidates(bases: &mut Vec<String>, options: SuiteOptions) {
    match options {
        SuiteOptions::InitialBase(base) | SuiteOptions::Base(base) => bases.push(base),
        SuiteOptions::Unreadable(other) => bases.extend(other),
        _ => {}
    }
}

// A writer can sit on a sibling branch of the spec's imports. Resolve the
// written binding to its declaration, then carry its possible bases only to
// modules that load the writer. Other specs can still prove the initializer.
pub(in super::super::super) fn imported_writes(
    files: &FileIdMap<CheckFileFacts>,
    modules: &PlaywrightModuleResolution,
) -> FxHashMap<PathBuf, Writes> {
    let scope = Scope {
        modules,
        writes: None,
    };
    let mut pending = Vec::new();
    for (path, file) in files {
        let Some(visits) = &file.visits else { continue };
        for (name, binding) in &visits.bindings {
            let Binding::WrittenImport(entries) = binding else {
                continue;
            };
            for (member, write) in entries {
                let target = if let Some(member) = member {
                    use crate::codebase::dependencies::extract::ImportedBindingKind;
                    let Some(import) = super::value_import(file, name)
                        .filter(|i| i.kind == ImportedBindingKind::Namespace)
                    else {
                        continue;
                    };
                    let Some(source) = modules.support_path(&import.specifier, path) else {
                        continue;
                    };
                    follow(
                        files,
                        &scope,
                        &source,
                        member,
                        &mut 256,
                        super::Lookup::Export,
                    )
                } else {
                    follow(files, &scope, path, name, &mut 256, super::Lookup::Options)
                };
                let Some(Value::Object(target)) = target else {
                    continue;
                };
                if let Some(id) = target.id {
                    let mut possible = write.bases.clone();
                    add_candidates(&mut possible, target.options);
                    pending.push((path, id, possible, write.may_replace_page));
                }
            }
        }
    }
    let mut writes = fx_map::<PathBuf, Writes>();
    if pending.is_empty() {
        return writes;
    }
    let importers = reachable_importers(files, modules, |_| {});
    for (writer, id, possible, may_replace_page) in pending {
        let mut seen = fx_set();
        let mut stack = vec![writer];
        while let Some(path) = stack.pop() {
            if !seen.insert(path) {
                continue;
            }
            if files
                .get(path)
                .is_some_and(|file| file.playwright.is_some())
            {
                let write = writes
                    .entry(path.clone())
                    .or_default()
                    .entry(id.clone())
                    .or_default();
                write.may_replace_page |= may_replace_page;
                let bases = &mut write.bases;
                bases.extend_from_slice(&possible);
                bases.sort_unstable();
                bases.dedup();
            }
            stack.extend(importers.get(path).into_iter().flatten().copied());
        }
    }
    writes
}

fn reachable_importers<'a>(
    files: &'a FileIdMap<CheckFileFacts>,
    modules: &PlaywrightModuleResolution,
    mut on_expand: impl FnMut(&'a PathBuf),
) -> FxHashMap<&'a PathBuf, Vec<&'a PathBuf>> {
    // Only imports reachable from a spec can carry a write back to it.
    // Keep every incoming edge, but expand shared support modules once.
    let mut importers = fx_map::<_, Vec<_>>();
    let mut paths = fx_map();
    let mut reachable = Vec::new();
    for (path, file) in files {
        paths.insert(path, file);
        if file.playwright.is_some() {
            reachable.push(path);
        }
    }
    let mut expanded = fx_set();
    while let Some(path) = reachable.pop() {
        if !expanded.insert(path) {
            continue;
        }
        on_expand(path);
        let file = paths[path];
        for import in &file.ts.imports {
            if matches!(import.kind, ImportKind::Type | ImportKind::RequireResolve) {
                continue;
            }
            if let Some(source) = modules.support_path(&import.specifier, path) {
                if let Some((&target, _)) = paths.get_key_value(&source) {
                    reachable.push(target);
                    importers.entry(target).or_default().push(path);
                }
            }
        }
    }
    importers
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
