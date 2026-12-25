use crate::extract::FileFacts;
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Eq, PartialEq)]
pub(crate) struct ValueOrigin {
    pub file: PathBuf,
    pub export: String,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub(crate) enum ValueOriginResolution {
    Resolved(ValueOrigin),
    Unresolved { seen_exports: Vec<String> },
}

pub(crate) fn resolve_value_origin<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    export: &str,
) -> ValueOriginResolution {
    let mut ctx = OriginResolver {
        facts,
        resolver,
        remapper,
        visited: HashSet::new(),
        seen_exports: BTreeSet::new(),
    };
    match ctx.resolve(path, export) {
        Some(origin) => ValueOriginResolution::Resolved(origin),
        None => ValueOriginResolution::Unresolved {
            seen_exports: ctx.seen_exports.into_iter().collect(),
        },
    }
}

struct OriginResolver<'a, R> {
    facts: &'a HashMap<PathBuf, FileFacts>,
    resolver: &'a R,
    remapper: &'a dyn crate::PathRemapper,
    visited: HashSet<(PathBuf, String)>,
    seen_exports: BTreeSet<String>,
}

impl<R: ImportResolverFacade> OriginResolver<'_, R> {
    fn follow(&mut self, path: &Path, specifier: &str, export: &str) -> Option<ValueOrigin> {
        self.seen_exports.insert(export.to_string());
        let next = self
            .resolver
            .resolve(specifier, path)
            .and_then(|next| self.remapper.remap(&next))?;
        self.resolve(&next, export)
    }

    fn resolve(&mut self, path: &Path, export: &str) -> Option<ValueOrigin> {
        self.seen_exports.insert(export.to_string());
        if !self
            .visited
            .insert((path.to_path_buf(), export.to_string()))
        {
            return None;
        }
        let file = self.facts.get(path)?;
        if file.exported_values.contains(export) {
            let local = file
                .exported_initializers
                .get(export)
                .map_or(export, String::as_str);
            if let Some((specifier, imported)) = imported_binding(file, local) {
                return self.follow(path, specifier, imported);
            }
            return Some(ValueOrigin {
                file: path.to_path_buf(),
                export: export.to_string(),
            });
        }
        if let Some((specifier, imported)) = file.export_from.get(export) {
            return self.follow(path, specifier, imported);
        }
        if export == "default" {
            if let Some(local) = file.default_export_alias.as_deref() {
                return self.resolve_local_alias(path, file, local, "default");
            }
        }
        if let Some((_, local)) = file
            .reexports
            .iter()
            .find(|(exported, _)| exported == export)
        {
            return self.resolve_local_alias(path, file, local, export);
        }
        if export == "default" {
            return None;
        }
        let mut matched = None;
        for specifier in &file.star_exports {
            let base = self.visited.clone();
            let origin = self.follow(path, specifier, export);
            let branch = std::mem::replace(&mut self.visited, base);
            let Some(origin) = origin else {
                continue;
            };
            if matched.as_ref().is_some_and(|previous| *previous != origin) {
                return None;
            }
            self.visited.extend(branch);
            matched = Some(origin);
        }
        matched
    }

    fn resolve_local_alias(
        &mut self,
        path: &Path,
        file: &FileFacts,
        local: &str,
        exported: &str,
    ) -> Option<ValueOrigin> {
        if let Some((specifier, imported)) = imported_binding(file, local) {
            return self.follow(path, specifier, imported);
        }
        Some(ValueOrigin {
            file: path.to_path_buf(),
            export: canonical_local_export(file, local, exported).to_string(),
        })
    }
}

pub(super) fn imported_binding<'a>(file: &'a FileFacts, local: &str) -> Option<(&'a str, &'a str)> {
    if let Some((specifier, imported)) = file.string_imports.get(local) {
        return Some((specifier.as_str(), imported.as_str()));
    }
    file.imports
        .iter()
        .find(|binding| binding.local == local)
        .map(|binding| (binding.source.as_str(), binding.imported.as_str()))
}

fn canonical_local_export<'a>(file: &'a FileFacts, local: &'a str, exported: &'a str) -> &'a str {
    if file.exported_values.contains(local) {
        return local;
    }
    if file
        .reexports
        .iter()
        .any(|(exp, loc)| exp == local && loc == local && !file.export_from.contains_key(exp))
    {
        return local;
    }
    file.reexports
        .iter()
        .filter(|(exp, loc)| loc == local && !file.export_from.contains_key(exp))
        .map(|(exp, _)| exp.as_str())
        .chain((file.default_export_alias.as_deref() == Some(local)).then_some("default"))
        .min()
        .unwrap_or(exported)
}

#[cfg(test)]
#[path = "value_exports_tests.rs"]
mod tests;
