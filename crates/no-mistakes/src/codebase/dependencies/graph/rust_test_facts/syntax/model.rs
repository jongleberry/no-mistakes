use super::super::RustUncertaintyKind;
use super::static_reads::StaticRead;
use super::{Binding, IncludeDecl};
use proc_macro2::LineColumn;
use std::path::PathBuf;

#[derive(Default)]
pub(crate) struct Parsed {
    pub(crate) std_feature_cfg: bool,
    pub(crate) test_only: bool,
    pub(crate) uncertain_modules: Vec<Vec<String>>,
    pub(crate) test_names: Option<Vec<String>>,
    pub(crate) has_test_functions: bool,
    pub(crate) has_macro_def: bool,
    pub(crate) has_macro_export: bool,
    pub(crate) unresolved_fixture_read: bool,
    pub(crate) std_feature_cfg_at: Option<LineColumn>,
    pub(crate) item_include_at: Option<LineColumn>,
    pub(crate) unjudgeable_include: bool,
    pub(crate) unjudgeable_test_macro: bool,
    pub(crate) opaque_item: bool,
    pub(crate) paths: Vec<ScopedPath>,
    pub(crate) modules: Vec<Module>,
    pub(crate) includes: Vec<IncludeDecl>,
    pub(crate) fixture_refs: Vec<String>,
    pub(crate) inline: Vec<Inline>,
    pub(crate) inline_modules: Vec<(Vec<String>, String)>,
    pub(crate) types: Vec<(Vec<String>, String)>,
    pub(crate) bindings: Vec<Binding>,
    pub(crate) macro_names: Vec<(String, LineColumn)>,
    pub(crate) uncertainties: Vec<(RustUncertaintyKind, LineColumn)>,
    pub(crate) static_reads: Vec<StaticRead>,
    /// Places that could read a file.
    pub(crate) may_read: Vec<LineColumn>,
    /// The first string holding a path separator.
    pub(crate) names_path: Option<LineColumn>,
    /// A `macro_rules!` here may read a file wherever it expands.
    pub(crate) reading_macro: bool,
    pub(crate) macro_defs: Vec<String>,
    pub(crate) item_include: bool,
    pub(crate) scope: Vec<String>,
    pub(crate) directory: PathBuf,
    pub(crate) source_relative: bool,
    pub(crate) block: Option<usize>,
    pub(super) glob: super::imports::Glob,
    pub(crate) blocks: Vec<Block>,
    pub(crate) test_module_depth: usize,
    pub(crate) generic_types: Vec<String>,
}

impl Parsed {
    pub(crate) fn uncertain(&mut self, kind: RustUncertaintyKind, at: LineColumn) {
        self.uncertainties.push((kind, at));
    }

    pub(crate) fn record_macro_name(&mut self, name: String, at: LineColumn) {
        if !self
            .macro_names
            .iter()
            .any(|(existing, _)| existing == &name)
        {
            self.macro_names.push((name, at));
        }
    }

    pub(crate) fn macro_at(&self, wanted: &str) -> Option<LineColumn> {
        self.macro_names
            .iter()
            .find(|(name, _)| name == wanted)
            .map(|(_, at)| *at)
    }
}

pub(crate) struct Block {
    pub(crate) parent: Option<usize>,
    pub(crate) bindings: Vec<Binding>,
    pub(crate) type_names: Vec<(Vec<String>, String)>,
}

#[derive(Clone)]
pub(crate) struct ScopedPath {
    pub(crate) block: Option<usize>,
    pub(crate) scope: Vec<String>,
    pub(crate) segments: Vec<String>,
    pub(crate) absolute: bool,
    pub(crate) import: Option<bool>,
}

#[derive(Clone)]
pub(crate) struct Module {
    pub(crate) scope: Vec<String>,
    pub(crate) name: String,
    pub(crate) directory: PathBuf,
    pub(crate) source_relative: bool,
    pub(crate) path: Option<PathBuf>,
    pub(crate) test_only: bool,
}

pub(crate) struct Inline {
    pub(crate) parent: Vec<String>,
    pub(crate) name: String,
    pub(crate) line: usize,
    pub(crate) paths: Vec<ScopedPath>,
}
