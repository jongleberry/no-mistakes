use super::{FileFacts, ImportResolverFacade, Want};
use crate::facts::class_fields::BOUND_DEFAULT;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(super) struct Follow<'a, R: ImportResolverFacade> {
    facts: &'a std::collections::HashMap<PathBuf, FileFacts>,
    resolver: &'a R,
    remapper: &'a dyn crate::PathRemapper,
    visited: HashSet<(PathBuf, String)>,
    pub(super) origin: Option<PathBuf>,
    pub(super) origin_binding: Option<String>,
}

impl<'a, R: ImportResolverFacade> Follow<'a, R> {
    pub(super) fn new(
        facts: &'a std::collections::HashMap<PathBuf, FileFacts>,
        resolver: &'a R,
        remapper: &'a dyn crate::PathRemapper,
    ) -> Self {
        Self {
            facts,
            resolver,
            remapper,
            visited: HashSet::new(),
            origin: None,
            origin_binding: None,
        }
    }

    pub(super) fn resolve(&mut self, path: &Path, local: &str, want: Want<'_>) -> Option<String> {
        let file = self.facts.get(path)?;
        // A local import wins over an `export { ... as local } from` of the same name.
        let (specifier, imported) = file
            .string_imports
            .get(local)
            .or_else(|| file.export_from.get(local))?
            .clone();
        self.follow_source(path, &specifier, &imported, want)
    }

    pub(super) fn follow_source(
        &mut self,
        path: &Path,
        specifier: &str,
        imported: &str,
        want: Want<'_>,
    ) -> Option<String> {
        let resolved = self.resolver.resolve(specifier, path)?;
        let resolved = self.remapper.remap(&resolved)?;
        if !self
            .visited
            .insert((resolved.clone(), imported.to_string()))
        {
            return None;
        }
        self.export_named(&resolved, imported, want)
    }

    fn export_named(&mut self, path: &Path, imported: &str, want: Want<'_>) -> Option<String> {
        if imported == BOUND_DEFAULT {
            // `export default new Queue("name")` has no binding to follow.
            if let Some(name) = self.facts.get(path)?.queue_exports.get(imported).cloned() {
                return Some(name);
            }
            let alias = self.facts.get(path)?.default_export_alias.as_deref();
            let name = alias.unwrap_or("default");
            return self.export_named(path, name, want);
        }
        let other = self.facts.get(path)?;
        let direct = match want {
            Want::Definition => self.local_definition(path, other, imported),
            _ => direct_export(other, imported, want),
        };
        if direct.is_some()
            || export::stable_query(want) && other.blocked_enqueue_exports.contains(imported)
        {
            return direct;
        }
        if let Some((specifier, name)) = other.export_from.get(imported).cloned() {
            if let Some(value) = self.follow_source(path, &specifier, &name, want) {
                return Some(value);
            }
        }
        if let Some(local) = export::imported_local(other, imported, want) {
            if let Some(value) = self.resolve(path, local, want) {
                return Some(value);
            }
        }
        if export::stable_query(want) && other.explicit_enqueue_exports.contains(imported) {
            return None;
        }
        for specifier in &other.star_exports {
            let Some(next) = self
                .resolver
                .resolve(specifier, path)
                .and_then(|next| self.remapper.remap(&next))
            else {
                continue;
            };
            if !self.visited.insert((next.clone(), imported.to_string())) {
                continue;
            }
            if let Some(value) = self.export_named(&next, imported, want) {
                return Some(value);
            }
        }
        None
    }

    fn local_definition(&mut self, path: &Path, file: &FileFacts, name: &str) -> Option<String> {
        if file.export_from.contains_key(name) {
            return None;
        }
        file.queue_exports.get(name)?;
        let local = file
            .reexports
            .iter()
            .find(|(exported, _)| exported == name)
            .map_or(name, |(_, local)| local);
        if let Some(queue_name) = file.queue_bindings.get(local) {
            self.origin = Some(path.to_path_buf());
            self.origin_binding = Some(local.to_string());
            return Some(queue_name.clone());
        }
        if local != name && self.visited.insert((path.to_path_buf(), local.to_string())) {
            return self
                .resolve(path, local, Want::Definition)
                .or_else(|| self.export_named(path, local, Want::Definition));
        }
        None
    }
}

#[path = "factory_resolve_export.rs"]
mod export;
use export::direct_export;
