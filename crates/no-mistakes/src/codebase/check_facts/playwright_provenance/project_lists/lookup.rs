use super::targets::{changes_target, Kind};
use super::{nested_target, resolve_repo_key, ExportKey};
use crate::codebase::check_facts::CheckFileFacts;
use crate::codebase::testing_analysis::reliability::{ImportedLocation, Location};
use crate::codebase::ts_resolver::ImportResolution;
use crate::codebase::ts_source::FileIdMap;
use crate::fx::{FxHashMap, FxHashSet, PathSet};
use no_mistakes_testing_engine::test_reliability::playwright_provenance::ImportRef;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) enum Lookup {
    Missing,
    Unreadable,
    Found(Vec<ImportedLocation>),
}

impl Lookup {
    fn combine(self, other: Self) -> Self {
        match (self, other) {
            (Self::Missing, next) | (next, Self::Missing) => next,
            _ => Self::Unreadable,
        }
    }
}

enum Step<'a> {
    Resolved(&'a [Location]),
    Redirect(Option<ExportKey>),
    Unreadable,
    Stars(&'a [String]),
    Missing,
}

fn classify<'a>(
    resolver: &dyn ImportResolution,
    visible: &PathSet,
    file: &Path,
    name: &str,
    kind: Kind,
    facts: &'a CheckFileFacts,
) -> Step<'a> {
    if let Some(exported) = &facts.exported_project_lists {
        if let Some(locations) = kind.locations(exported, name) {
            return Step::Resolved(locations);
        }
        if let Some(alias) = exported.aliases.get(name) {
            return Step::Redirect(resolve_repo_key(resolver, visible, file, alias));
        }
    }
    if let Some(binding) = facts
        .ts
        .exported_bindings
        .iter()
        .find(|b| b.exported == name)
    {
        return match binding
            .specifier
            .as_deref()
            .filter(|_| binding.local != "*")
        {
            Some(spec) => {
                let import = ImportRef::new(spec, &binding.local);
                Step::Redirect(resolve_repo_key(resolver, visible, file, &import))
            }
            None => Step::Unreadable,
        };
    }
    if name == "default" {
        Step::Missing
    } else {
        Step::Stars(&facts.ts.star_reexport_specifiers)
    }
}

pub(super) fn enqueue_next(
    resolver: &dyn ImportResolution,
    visible: &PathSet,
    file: &Path,
    name: &str,
    kind: Kind,
    facts: &CheckFileFacts,
    next: &mut Vec<(PathBuf, Arc<str>, Kind)>,
) {
    match classify(resolver, visible, file, name, kind, facts) {
        Step::Resolved(locations) => {
            for location in locations {
                if let Some(((target, dep_name), kind)) =
                    nested_target(resolver, visible, file, location)
                {
                    next.push((target, dep_name, kind));
                }
            }
        }
        Step::Redirect(Some(target)) if !changes_target(resolver, file, facts, &target) => {
            next.push((target.0, target.1, kind));
        }
        Step::Stars(specs) => {
            for spec in specs {
                let import = ImportRef::new(spec, name);
                if let Some(target) = resolve_repo_key(resolver, visible, file, &import) {
                    if !changes_target(resolver, file, facts, &target) {
                        next.push((target.0, target.1, kind));
                    }
                }
            }
        }
        Step::Redirect(_) | Step::Unreadable | Step::Missing => {}
    }
}

pub(super) fn resolve_export(
    resolver: &dyn ImportResolution,
    visible: &PathSet,
    facts: &FileIdMap<CheckFileFacts>,
    support: &FxHashMap<PathBuf, CheckFileFacts>,
    key: &ExportKey,
    kind: Kind,
    visiting: &mut FxHashSet<ExportKey>,
) -> Lookup {
    if !visiting.insert(key.clone()) {
        return Lookup::Unreadable;
    }
    let result = resolve_inner(resolver, visible, facts, support, key, kind, visiting);
    visiting.remove(key);
    result
}

fn resolve_inner(
    resolver: &dyn ImportResolution,
    visible: &PathSet,
    facts: &FileIdMap<CheckFileFacts>,
    support: &FxHashMap<PathBuf, CheckFileFacts>,
    (file, name): &ExportKey,
    kind: Kind,
    visiting: &mut FxHashSet<ExportKey>,
) -> Lookup {
    let Some(file_facts) = support
        .get(file)
        .or_else(|| facts.get(file))
        .filter(|f| f.parse_error.is_none() && f.parsed)
    else {
        return Lookup::Unreadable;
    };
    match classify(resolver, visible, file, name.as_ref(), kind, file_facts) {
        Step::Resolved(locations) => {
            let mut entries = Vec::with_capacity(locations.len());
            for location in locations {
                if let Some((target, kind)) = nested_target(resolver, visible, file, location) {
                    if let Lookup::Found(nested) =
                        resolve_export(resolver, visible, facts, support, &target, kind, visiting)
                    {
                        entries.extend(nested);
                        continue;
                    }
                }
                entries.push(ImportedLocation {
                    file: file.clone(),
                    location: location.clone(),
                });
            }
            Lookup::Found(entries)
        }
        Step::Redirect(Some(target)) => {
            if changes_target(resolver, file, file_facts, &target) {
                Lookup::Unreadable
            } else {
                resolve_export(resolver, visible, facts, support, &target, kind, visiting)
            }
        }
        Step::Redirect(None) | Step::Unreadable => Lookup::Unreadable,
        Step::Missing => Lookup::Missing,
        Step::Stars(specs) => {
            let mut found = Lookup::Missing;
            for spec in specs {
                let import = ImportRef::new(spec, name);
                let next = match resolve_repo_key(resolver, visible, file, &import) {
                    Some(target) if !changes_target(resolver, file, file_facts, &target) => {
                        resolve_export(resolver, visible, facts, support, &target, kind, visiting)
                    }
                    _ => Lookup::Unreadable,
                };
                found = found.combine(next);
                if matches!(found, Lookup::Unreadable) {
                    return Lookup::Unreadable;
                }
            }
            found
        }
    }
}
