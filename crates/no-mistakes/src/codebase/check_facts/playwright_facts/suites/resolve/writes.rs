use super::super::layers::{LayerId, ObjectBinding};
use super::super::SuiteOptions;
use super::{follow, Binding, CheckFileFacts, FileIdMap, PlaywrightModuleResolution, Value};
use crate::fx::{fx_map, fx_set, FxHashMap};
use no_mistakes_ts_facts::extract::ImportKind;
use std::path::PathBuf;

#[derive(Default)]
pub(in super::super::super) struct Write {
    bases: Vec<String>,
    may_replace_page: bool,
}

pub(in super::super::super) type Writes = FxHashMap<LayerId, Write>;

pub(in super::super) struct Scope<'a> {
    pub(in super::super) modules: &'a PlaywrightModuleResolution,
    // None only while finding the declaration behind a written import.
    pub(in super::super) writes: Option<&'a Writes>,
}

impl Scope<'_> {
    pub(super) fn object(&self, object: &ObjectBinding) -> Value {
        let mut object = object.clone();
        if let Some(write) = object.id.as_ref().and_then(|id| self.writes?.get(id)) {
            object.may_replace_page |= write.may_replace_page;
            object.options = SuiteOptions::Unreadable(write.bases.clone());
        }
        Value::Object(object)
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
            let Binding::Object(ObjectBinding {
                id: None,
                may_replace_page,
                options: SuiteOptions::Unreadable(bases),
            }) = binding
            else {
                continue;
            };
            let Some(Value::Object(target)) =
                follow(files, &scope, path, name, &mut 256, super::Lookup::Options)
            else {
                continue;
            };
            if let Some(id) = target.id {
                let mut possible = bases.clone();
                match target.options {
                    SuiteOptions::InitialBase(base) | SuiteOptions::Base(base) => {
                        possible.push(base);
                    }
                    SuiteOptions::Unreadable(other) => possible.extend(other),
                    _ => {}
                }
                pending.push((path, id, possible, *may_replace_page));
            }
        }
    }
    let mut writes = fx_map::<PathBuf, Writes>();
    if pending.is_empty() {
        return writes;
    }
    let mut importers = fx_map::<_, Vec<_>>();
    for (path, file) in files {
        for import in &file.ts.imports {
            if matches!(import.kind, ImportKind::Type | ImportKind::RequireResolve) {
                continue;
            }
            if let Some(source) = modules.support_path(&import.specifier, path) {
                importers.entry(source).or_default().push(path);
            }
        }
    }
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
