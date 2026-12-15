use super::{AnnotationHeads, Span};
use no_mistakes_ts_facts::{extract::ExtractedImport, module_facts::TypeScriptModuleFacts};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::Arc,
};
pub type FailedSqlSources = BTreeSet<PathBuf>;
#[derive(Clone)]
pub struct HeadInput {
    pub module_bindings: Option<Arc<TypeScriptModuleFacts>>,
    pub parse_error: Option<String>,
    pub operational_error: Option<String>,
    pub fatal_parse_error: bool,
}
pub struct HeadFile<'a> {
    pub heads: Option<&'a AnnotationHeads>,
    pub module: Option<&'a TypeScriptModuleFacts>,
    pub imports: &'a [ExtractedImport],
    pub failed: bool,
}
pub trait HeadHost {
    fn iter(&self) -> impl Iterator<Item = (&PathBuf, HeadFile<'_>)>;
    fn get(&self, path: &Path) -> Option<HeadFile<'_>>;
    fn heads_mut(&mut self, path: &Path) -> Option<&mut AnnotationHeads>;
    fn record(&mut self, path: &Path, span: Span, failures: FailedSqlSources);
}
pub(super) fn source_failed(files: &impl HeadHost, path: &Path) -> bool {
    files.get(path).is_some_and(|file| file.failed)
}
