use super::super::facts::{Facts, Item};
use super::super::load_kind;
use super::object_values::Owner;
use super::Loader;
use anyhow::Result;
use no_mistakes_core::codebase::ts_resolver::ImportResolverFacade;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_ts_facts::derived_arrays::Val;
use std::path::{Path, PathBuf};

impl Loader<'_> {
    pub(super) fn resolve_import(&self, path: &Path, specifier: &str) -> Option<(PathBuf, String)> {
        let kind = load_kind::import_kind(path, self.resolver);
        let resolved = self
            .resolver
            .and_then(|resolver| resolver.resolve_for_load(specifier, path, kind))?;
        let display = relative_slash_path(self.root, &resolved);
        Some((resolved, display))
    }

    pub(super) fn spread_values(
        &mut self,
        path: &Path,
        file: &str,
        owner: &str,
        facts: &Facts,
        target: &str,
    ) -> Result<Vec<Val>> {
        self.binding_array_values(path, file, owner, facts, target, "it spreads")
    }

    pub(super) fn alias_array_values(
        &mut self,
        path: &Path,
        file: &str,
        owner: &str,
        facts: &Facts,
        target: &str,
    ) -> Result<Vec<Val>> {
        self.binding_array_values(path, file, owner, facts, target, "it references")
    }

    pub(super) fn binding_array_values(
        &mut self,
        path: &Path,
        file: &str,
        owner: &str,
        facts: &Facts,
        target: &str,
        prefix: &str,
    ) -> Result<Vec<Val>> {
        if facts.consts.contains_key(target) {
            return self.local_values(path, file, target);
        }
        let Some((specifier, imported)) = facts.imports.get(target) else {
            let reason = format!("{prefix} `{target}`, which is not a const or an import");
            return Err(self.fail(owner, file, &reason));
        };
        if facts.mutated.contains(target) {
            return Err(self.fail(target, file, "it is changed after its declaration"));
        }
        let Some((resolved, display)) = self.resolve_import(path, specifier) else {
            let reason = format!("{prefix} `{target}` from `{specifier}`, which does not resolve");
            return Err(self.fail(owner, file, &reason));
        };
        self.exported_values(&resolved, &display, imported)
    }

    pub(super) fn resolve_items(
        &mut self,
        path: &Path,
        file: &str,
        owner: &str,
        facts: &Facts,
        items: Vec<Item>,
    ) -> Result<Vec<Val>> {
        let mut values = Vec::new();
        for item in items {
            match item {
                Item::Literal(id) => values.push(Val::Str(id)),
                Item::Spread(t) => {
                    values.extend(self.spread_values(path, file, owner, facts, &t)?);
                }
                Item::ObjectValuesFlat(c) => {
                    values.extend(self.object_values_flat(path, file, owner, facts, c)?);
                }
            }
        }
        Ok(values)
    }

    pub(super) fn property_array_values(
        &mut self,
        owner: &Owner<'_>,
        key: &str,
        target: &str,
    ) -> Result<Vec<Val>> {
        if owner.facts.consts.contains_key(target) {
            return self.local_values(owner.path, owner.file, target);
        }
        let Some((specifier, imported)) = owner.facts.imports.get(target) else {
            return Err(self.fail_owner(
                owner,
                &format!(
                    "property `{key}` references `{target}`, which is not a const or an import"
                ),
            ));
        };
        if owner.facts.mutated.contains(target) {
            return Err(self.fail(target, owner.file, "it is changed after its declaration"));
        }
        let Some((resolved, display)) = self.resolve_import(owner.path, specifier) else {
            return Err(self.fail_owner(
                owner,
                &format!(
                    "property `{key}` references `{target}` from `{specifier}`, which does not resolve"
                ),
            ));
        };
        self.exported_values(&resolved, &display, imported)
    }
}
