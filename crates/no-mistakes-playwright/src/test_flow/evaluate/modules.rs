use super::{Class, FileFacts};
use crate::schema::ImportRef;
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_semantic::SymbolId;
use std::path::Path;

pub trait Modules<'a> {
    fn expect(&self, importer: &'a Path, import: &ImportRef) -> bool;
    fn class(&self, importer: &'a Path, import: &ImportRef) -> Option<(&'a Path, &'a Class)>;
    fn registrar(&self, importer: &Path, import: &ImportRef) -> Result<bool, &'static str>;
    fn file_facts(&self, _file: &'a Path) -> Option<&'a FileFacts> {
        None
    }
    /// The file and local name an import resolves to.
    fn export(&self, _importer: &'a Path, _import: &ImportRef) -> Option<(&'a Path, &'a str)> {
        None
    }
    fn dynamic(
        &self,
        _file: &'a Path,
        _import: &ImportRef,
    ) -> Result<(&'a Path, &'a str), &'static str> {
        Err("could not resolve the dynamic import")
    }
    fn const_strings(
        &self,
        _file: &'a Path,
    ) -> Option<&'a FxHashMap<SymbolId, std::sync::Arc<str>>> {
        None
    }
}
