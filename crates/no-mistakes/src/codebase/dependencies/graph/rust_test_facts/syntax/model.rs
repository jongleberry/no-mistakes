use super::{Binding, IncludeDecl};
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
    pub(crate) std_feature_cfg_line: Option<usize>,
    pub(crate) item_include_line: Option<usize>,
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
    pub(crate) macro_names: Vec<(String, usize)>,
    pub(crate) uncertainties: Vec<super::super::RustUncertainty>,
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
    pub(crate) fn uncertain(&mut self, kind: super::super::RustUncertaintyKind, line: usize) {
        let uncertainty = super::super::RustUncertainty::at(kind, line);
        if !self.uncertainties.contains(&uncertainty) {
            self.uncertainties.push(uncertainty);
        }
    }

    pub(crate) fn record_macro_name(&mut self, name: String, line: usize) {
        if !self
            .macro_names
            .iter()
            .any(|(existing, _)| existing == &name)
        {
            self.macro_names.push((name, line));
        }
    }

    pub(crate) fn macro_line(&self, wanted: &str) -> Option<usize> {
        self.macro_names
            .iter()
            .find(|(name, _)| name == wanted)
            .map(|(_, line)| *line)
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
