use super::super::facts::Facts;
use super::super::load_kind;
use super::Loader;
use crate::codebase::ts_resolver::ImportResolverFacade;
use crate::codebase::ts_source::relative_slash_path;
use anyhow::Result;
use no_mistakes_ts_facts::derived_arrays::Val;
use std::path::Path;

impl Loader<'_> {
    pub(super) fn spread_values(
        &mut self,
        path: &Path,
        file: &str,
        owner: &str,
        facts: &Facts,
        target: &str,
    ) -> Result<Vec<Val>> {
        if facts.consts.contains_key(target) {
            return self.local_values(path, file, target);
        }
        let Some((specifier, imported)) = facts.imports.get(target) else {
            let reason = format!("it spreads `{target}`, which is not a const or an import");
            return Err(self.fail(owner, file, &reason));
        };
        if facts.mutated.contains(target) {
            return Err(self.fail(target, file, "it is changed after its declaration"));
        }
        let kind = load_kind::import_kind(path, self.resolver);
        let resolved = self
            .resolver
            .and_then(|resolver| resolver.resolve_for_load(specifier, path, kind));
        let Some(resolved) = resolved else {
            let reason = format!("it spreads `{target}` from `{specifier}`, which does not resolve");
            return Err(self.fail(owner, file, &reason));
        };
        let display = relative_slash_path(self.root, &resolved);
        self.exported_values(&resolved, &display, imported)
    }
}
