//! Read-only projections of the request's prepared facts and canonical edges.
use no_mistakes_postgres_engine::{EmbeddedSqlFileFacts, EmbeddedSqlOptions};
use no_mistakes_ts_facts::extract::{
    CallableId, ExportedBinding, ExtractedImport, FunctionCall, ImportedBinding, ValueFlowFacts,
};
use std::path::{Path, PathBuf};
#[derive(Clone, Copy)]
pub struct FileFacts<'a> {
    pub value_flow: &'a ValueFlowFacts,
    pub parse_error: Option<&'a str>,
    pub operational_error: Option<&'a str>,
    pub imports: &'a [ExtractedImport],
    pub imported_bindings: &'a [ImportedBinding],
    pub exported_bindings: &'a [ExportedBinding],
    pub function_calls: &'a [FunctionCall],
    pub callable_bindings: &'a [(usize, String, CallableId)],
    pub callable_scope_ids: &'a [(CallableId, String)],
    pub star_reexport_specifiers: &'a [String],
    pub eager_require_specifiers: &'a [String],
}

pub trait Facts {
    fn graph_file_universe(&self) -> &[PathBuf];
    fn get_ts_facts(&self, path: &Path) -> Option<FileFacts<'_>>;
    fn ts_files(&self) -> Box<dyn Iterator<Item = (&PathBuf, &ValueFlowFacts)> + '_>;
    fn embedded_sql(
        &self,
        path: &Path,
        options: &EmbeddedSqlOptions,
    ) -> anyhow::Result<&EmbeddedSqlFileFacts>;
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Import,
    Require,
    Other,
}

pub enum Target<'a> {
    File(&'a Path),
    Module(&'a str),
    Other,
}

pub type Dependencies<'a> = Box<dyn Iterator<Item = (Target<'a>, Edge)> + 'a>;
pub trait Graph {
    fn dependencies(&self, file: &Path) -> Option<Dependencies<'_>>;
    fn imported_type(&self, file: &Path, name: &str) -> Option<(PathBuf, String)>;
    fn unique_call(&self, file: &Path, offset: u32) -> Option<(&Path, &CallableId)>;
    fn local_calls(&self, file: &Path, visit: &mut dyn FnMut(u32, Option<CallableId>, CallableId));
}
