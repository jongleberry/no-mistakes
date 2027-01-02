use super::{Export, ExportSearch, Modules};
use no_mistakes_playwright::schema::ImportRef;
use std::{
    path::Path,
    sync::{Arc, OnceLock},
};

type Local<'a> = Result<(&'a Path, &'a str), &'static str>;
pub(super) type DynamicExports<'a> =
    OnceLock<dashmap::DashMap<(&'a Path, Arc<str>), Local<'a>, rustc_hash::FxBuildHasher>>;

impl<'a> Modules<'a> {
    pub fn dynamic_export(
        &self,
        importer: &Path,
        import: &ImportRef,
    ) -> Result<(&'a Path, &'a str), &'static str> {
        use no_mistakes_core::codebase::dependencies::extract::ImportKind;
        let file = self
            .graph
            .resolved_runtime_import_file_for_kind(importer, &import.specifier, ImportKind::Dynamic)
            .ok_or("could not resolve the dynamically imported module")?;
        // A lazy dependency may be exposed through a broad barrel. Search
        // all star exports for ambiguity once per module and requested name.
        let cache = self.dynamic.get_or_init(Default::default);
        let key = (file, Arc::clone(&import.name));
        if let Some(answer) = cache.get(&key) {
            return *answer;
        }
        *cache
            .entry(key)
            .or_insert_with(|| self.resolve_dynamic(file, &import.name))
    }

    fn resolve_dynamic(&self, file: &'a Path, name: &str) -> Local<'a> {
        let mut search = ExportSearch {
            wide: true,
            ..Default::default()
        };
        match self.search_file(file, name, &mut search)? {
            Some(Export::Local(file, facts, local)) if facts.parse_error.is_none() => {
                Ok((file, local))
            }
            _ => Err("could not establish a local value export for the dynamic import"),
        }
    }

    /// The file and local name that an import resolves to.
    pub fn local_export(
        &self,
        importer: &'a Path,
        import: &ImportRef,
    ) -> Option<(&'a Path, &'a str)> {
        let mut search = ExportSearch::default();
        let export = self.import(importer, &import.specifier, &import.name, &mut search);
        match export.ok()?? {
            Export::Local(file, _, name) => Some((file, name)),
            _ => None,
        }
    }
}
