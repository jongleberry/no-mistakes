use super::{Export, ExportSearch, Modules};
use no_mistakes_playwright::schema::ImportRef;
use std::path::Path;

impl<'a> Modules<'a> {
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
